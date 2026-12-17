import React from 'react';

export type IconButtonProps = React.ButtonHTMLAttributes<HTMLButtonElement>;

/**
 * Shared icon button primitive enforcing WCAG 2.2 SC 2.5.8 (Target Size Minimum)
 * via Technique C42 (`min-w-6 min-h-6` = 24x24 CSS px).
 */
export const IconButton = React.forwardRef<HTMLButtonElement, IconButtonProps>(
  ({ type = 'button', className = '', children, ...props }, ref) => {
    return (
      <button
        ref={ref}
        type={type}
        className={`inline-flex items-center justify-center min-w-6 min-h-6 shrink-0 ${className}`.trim()}
        {...props}
      >
        {children}
      </button>
    );
  }
);

IconButton.displayName = 'IconButton';
