import React from 'react';
import { StorageStats } from '../../types';
import {
  CacheAllocationCard,
  CacheLocationCard,
  DatabaseStorageCard,
  BlockedContentCard,
  SystemStartupCard,
} from './StorageCards';

interface CacheSliderProps {
  stats: StorageStats | null;
  onStatsUpdated?: () => void;
}

export const CacheSlider: React.FC<CacheSliderProps> = ({ stats, onStatsUpdated }) => {
  return (
    <div className="max-w-3xl mx-auto space-y-4">
      <CacheAllocationCard stats={stats} onStatsUpdated={onStatsUpdated} />
      <SystemStartupCard />
      <CacheLocationCard />
      <DatabaseStorageCard stats={stats} onStatsUpdated={onStatsUpdated} />
      <BlockedContentCard />
    </div>
  );
};
