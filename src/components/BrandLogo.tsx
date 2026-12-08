import React from 'react';

export function BrandLogo({ size = 36 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 128 128"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="livesubLogoBg" x1="10" y1="8" x2="118" y2="122" gradientUnits="userSpaceOnUse">
          <stop stopColor="#3B82F6" />
          <stop offset="1" stopColor="#1D4ED8" />
        </linearGradient>
      </defs>
      <rect x="6" y="6" width="116" height="116" rx="28" fill="url(#livesubLogoBg)" />
      <rect x="6" y="6" width="116" height="116" rx="28" stroke="#FFFFFF" strokeOpacity="0.22" strokeWidth="2.5" />
      <g transform="translate(54, 72) scale(0.78) translate(-54, -72)">
        <path
          d="M32 45 H74 C82.837 45 90 52.163 90 61 V75 C90 83.837 82.837 91 74 91 H45 L30 100 C27.8 101.3 25 99.7 25 97.1 V86.5 C20.8 83.6 18 78.7 18 73 V61 C18 52.163 25.163 45 32 45 Z"
          fill="#FFFFFF"
        />
        <rect x="32" y="59" width="42" height="7.5" rx="3.75" fill="#1D4ED8" />
        <rect x="32" y="72.5" width="28" height="7" rx="3.5" fill="#60A5FA" />
      </g>
      <path d="M 78.9 28.5 A 26.0 26.0 0 0 1 99.5 49.1" stroke="#FFFFFF" strokeWidth="6.5" strokeLinecap="round" />
      <path
        d="M 81.5 14.6 A 40.1 40.1 0 0 1 113.4 46.5"
        stroke="#FFFFFF"
        strokeOpacity="0.85"
        strokeWidth="6.1"
        strokeLinecap="round"
      />
    </svg>
  );
}
