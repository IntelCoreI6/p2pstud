// src-tauri/src/p2p/lan_discovery.rs
// Local Area Network (LAN) & loopback peer discovery via UDP broadcast.
// Discovers swarm peers on the same local network within seconds, completely
// offline without any external server dependency.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iroh::{Endpoint, SecretKey};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::sync::Semaphore;

use crate::p2p::network_profile::{
    get_cached_or_detect_ssid, get_sanitized_our_addr, is_campus_stealth_active,
    resolve_network_profile, NetworkProfile,
};
use crate::p2p::rendezvous::{
    connect_and_sync_discovered_peer, deobfuscate_ticket, get_active_peer_count,
    is_valid_announcement_timestamp, obfuscate_ticket, RendezvousAnnouncement,
};
use crate::storage::db::Database;

pub const LAN_DISCOVERY_PORT: u16 = 27888;

/// Create a reusable broadcast UDP socket.
fn create_discovery_socket(port: u16) -> Option<tokio::net::UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).ok()?;
    let _ = socket.set_reuse_address(true);
    let _ = socket.set_broadcast(true);
    let _ = socket.set_nonblocking(true);

    let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port);
    if socket.bind(&bind_addr.into()).is_ok() {
        let std_socket: std::net::UdpSocket = socket.into();
        tokio::net::UdpSocket::from_std(std_socket).ok()
    } else {
        // Fallback: bind to an ephemeral port to allow outgoing broadcast even if port is occupied
        let fallback_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);
        let _ = socket.bind(&fallback_addr.into());
        let std_socket: std::net::UdpSocket = socket.into();
        tokio::net::UdpSocket::from_std(std_socket).ok()
    }
}

/// Start local LAN & loopback peer discovery in the background.
pub fn start_lan_discovery(
    endpoint: Endpoint,
    secret_key: SecretKey,
    db: Arc<Database>,
    store: iroh_blobs::store::fs::FsStore,
) {
    let recv_socket = match create_discovery_socket(LAN_DISCOVERY_PORT) {
        Some(s) => Arc::new(s),
        None => {
            tracing::warn!("Failed to bind LAN discovery socket on port {}", LAN_DISCOVERY_PORT);
            return;
        }
    };

    let send_socket = recv_socket.clone();
    let our_node_id = endpoint.id().to_string();

    // 1. Broadcast Task (announces our presence to 255.255.255.255 and 127.0.0.1)
    let ep_send = endpoint.clone();
    let db_send = db.clone();
    let sk_send = secret_key.clone();
    let node_id_broadcast = our_node_id.clone();

    tokio::spawn(async move {
        let broadcast_addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, LAN_DISCOVERY_PORT));
        let loopback_addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, LAN_DISCOVERY_PORT));

        loop {
            let (profile, _) = resolve_network_profile(&db_send, get_cached_or_detect_ssid().as_deref());
            // AUDIT-12: Gate on both resolved profile and atomic transition flag
            let is_campus = profile == NetworkProfile::Campus || is_campus_stealth_active();

            let peer_count = get_active_peer_count(&db_send, &node_id_broadcast);
            let next_delay = if is_campus {
                Duration::from_secs(15)
            } else if peer_count == 0 {
                Duration::from_secs(3)
            } else {
                Duration::from_secs(12)
            };

            let secret = db_send
                .get_setting("network_secret")
                .unwrap_or_default()
                .unwrap_or_default();

            let our_addr = get_sanitized_our_addr(&ep_send, &db_send);
            let our_ticket = iroh_tickets::endpoint::EndpointTicket::new(our_addr).to_string();
            let masked_ticket = obfuscate_ticket(&our_ticket, &secret);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();

            let announcement = RendezvousAnnouncement::sign(
                node_id_broadcast.clone(),
                masked_ticket,
                now,
                &sk_send,
            );

            if let Ok(payload) = serde_json::to_vec(&announcement) {
                // If on Campus/Eduroam, NEVER broadcast to 255.255.255.255!
                // Sending subnet-wide broadcast on port 27888 triggers campus WIDS/WIPS IDS alerts.
                // Only send to 127.0.0.1 on loopback for multi-instance testing on the same host.
                if !is_campus {
                    let _ = send_socket.send_to(&payload, broadcast_addr).await;
                }
                let _ = send_socket.send_to(&payload, loopback_addr).await;
            }

            tokio::time::sleep(next_delay).await;
        }
    });

    // 2. Receiver Task (listens for peer broadcasts and auto-connects)
    let ep_recv = endpoint.clone();
    let db_recv = db.clone();
    let store_recv = store.clone();

    tokio::spawn(async move {
        const MAX_CONCURRENT_LAN_DIALS: usize = 4;
        const LAN_DIAL_COOLDOWN: Duration = Duration::from_secs(30);
        const MAX_COOLDOWN_ENTRIES: usize = 256;

        let dial_semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_LAN_DIALS));
        let mut peer_cooldowns: HashMap<String, Instant> = HashMap::new();
        let mut buf = [0u8; 4096];
        loop {
            match recv_socket.recv_from(&mut buf).await {
                Ok((len, from_addr)) => {
                    let (profile, _) = resolve_network_profile(&db_recv, get_cached_or_detect_ssid().as_deref());
                    // On campus networks (or during OS network transition), ignore non-loopback packets
                    if (profile == NetworkProfile::Campus || is_campus_stealth_active())
                        && !from_addr.ip().is_loopback()
                    {
                        continue;
                    }

                    if let Ok(peer) = serde_json::from_slice::<RendezvousAnnouncement>(&buf[..len]) {
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();

                        if peer.node_id != our_node_id
                            && is_valid_announcement_timestamp(peer.timestamp, now)
                        {
                            let canonical_peer = crate::storage::db::to_canonical_node_id(&peer.node_id);
                            let now_inst = Instant::now();
                            if let Some(last) = peer_cooldowns.get(&canonical_peer) {
                                if now_inst.duration_since(*last) < LAN_DIAL_COOLDOWN {
                                    continue;
                                }
                            }

                            if !peer.verify() {
                                continue;
                            }

                            let Ok(parsed_peer_id) = peer.node_id.parse::<iroh::EndpointId>() else {
                                continue;
                            };
                            if !crate::p2p::sync::is_peer_sync_due(
                                parsed_peer_id,
                                crate::p2p::sync::DEFAULT_PEER_SYNC_COOLDOWN,
                            ) {
                                continue;
                            }

                            // Bound cooldown map size
                            if peer_cooldowns.len() >= MAX_COOLDOWN_ENTRIES {
                                peer_cooldowns.retain(|_, t| now_inst.duration_since(*t) < LAN_DIAL_COOLDOWN);
                                if peer_cooldowns.len() >= MAX_COOLDOWN_ENTRIES {
                                    continue;
                                }
                            }
                            peer_cooldowns.insert(canonical_peer, now_inst);

                            let Ok(permit) = dial_semaphore.clone().try_acquire_owned() else {
                                continue;
                            };

                            let secret = db_recv
                                .get_setting("network_secret")
                                .unwrap_or_default()
                                .unwrap_or_default();

                            let ticket_str = deobfuscate_ticket(&peer.ticket, &secret)
                                .unwrap_or(peer.ticket);

                            let ep_task = ep_recv.clone();
                            let db_task = db_recv.clone();
                            let store_task = store_recv.clone();
                            let peer_id = peer.node_id;

                            // AUDIT-19: Spawn bounded dial task so UDP receive loop never blocks
                            tokio::spawn(async move {
                                let _permit = permit;
                                let _ = tokio::time::timeout(
                                    Duration::from_secs(15),
                                    connect_and_sync_discovered_peer(
                                        &ep_task,
                                        &db_task,
                                        &store_task,
                                        &ticket_str,
                                        &peer_id,
                                    ),
                                )
                                .await;
                            });
                        }
                    }
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }
    });
}
