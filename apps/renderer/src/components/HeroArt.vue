<template>
  <svg class="hero-art" viewBox="0 0 560 320" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">
    <defs>
      <radialGradient id="ha-sun" cx="50%" cy="45%" r="60%">
        <stop offset="0" stop-color="#FFF6E3" />
        <stop offset="0.55" stop-color="#FFD79A" />
        <stop offset="1" stop-color="#FF9C6E" />
      </radialGradient>
      <linearGradient id="ha-top" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#FFE2B8" />
        <stop offset="1" stop-color="#FFB37A" />
      </linearGradient>
      <linearGradient id="ha-left" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#8A3A4E" />
        <stop offset="1" stop-color="#5A2134" />
      </linearGradient>
      <linearGradient id="ha-right" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#632539" />
        <stop offset="1" stop-color="#431727" />
      </linearGradient>
      <linearGradient id="ha-water" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#B8F3FF" stop-opacity="0.95" />
        <stop offset="1" stop-color="#5BC8E8" stop-opacity="0" />
      </linearGradient>
      <linearGradient id="ha-fade" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0" stop-color="#E2545B" />
        <stop offset="1" stop-color="#E2545B" stop-opacity="0" />
      </linearGradient>
    </defs>

    <!-- sun and glow -->
    <circle cx="404" cy="92" r="104" fill="#FFF1D8" opacity="0.14" />
    <circle cx="404" cy="92" r="78" fill="#FFF1D8" opacity="0.16" />
    <circle cx="404" cy="92" r="58" fill="url(#ha-sun)" />
    <circle cx="404" cy="92" r="70" fill="none" stroke="#FFE9C6" stroke-opacity="0.35" stroke-width="1.5" stroke-dasharray="2 10" stroke-linecap="round" />

    <!-- pixel clouds -->
    <g fill="#FFF3E4" opacity="0.82">
      <rect x="56" y="58" width="70" height="12" rx="3" />
      <rect x="70" y="46" width="40" height="12" rx="3" />
      <rect x="30" y="70" width="46" height="10" rx="3" opacity="0.7" />
    </g>
    <g fill="#FFF3E4" opacity="0.42">
      <rect x="232" y="38" width="52" height="10" rx="3" />
      <rect x="244" y="28" width="28" height="10" rx="3" />
    </g>
    <g fill="#FFF3E4" opacity="0.3">
      <rect x="492" y="150" width="44" height="9" rx="3" />
      <rect x="504" y="141" width="22" height="9" rx="3" />
    </g>

    <!-- small floating cubes -->
    <g>
      <polygon points="292,124 308,133 292,142 276,133" fill="url(#ha-top)" />
      <polygon points="276,133 292,142 292,160 276,151" fill="url(#ha-left)" />
      <polygon points="292,142 308,133 308,151 292,160" fill="url(#ha-right)" />
    </g>
    <g>
      <polygon points="476,228 490,236 476,244 462,236" fill="#A9EDC9" />
      <polygon points="462,236 476,244 476,259 462,251" fill="#3F8F7A" />
      <polygon points="476,244 490,236 490,251 476,259" fill="#2E6C63" />
    </g>
    <g opacity="0.9">
      <polygon points="452,100 462,106 452,112 442,106" fill="#FFE2B8" />
      <polygon points="442,106 452,112 452,122 442,116" fill="#8A3A4E" />
      <polygon points="452,112 462,106 462,116 452,122" fill="#632539" />
    </g>

    <!-- main floating island -->
    <g>
      <!-- hanging rock -->
      <polygon points="310,236 322,262 338,256 348,292 366,268 382,300 398,270 414,282 430,254 446,238 410,246 350,248" fill="#3B1524" opacity="0.92" />
      <polygon points="338,256 348,292 362,262" fill="#56223A" opacity="0.7" />
      <!-- cube faces -->
      <polygon points="308,158 372,192 372,292 308,252" fill="url(#ha-left)" />
      <polygon points="372,192 436,158 436,252 372,292" fill="url(#ha-right)" />
      <polygon points="372,124 436,158 372,192 308,158" fill="url(#ha-top)" />
      <!-- grass lip -->
      <polygon points="308,158 372,192 372,206 308,172" fill="#FFC98F" opacity="0.55" />
      <polygon points="372,192 436,158 436,172 372,206" fill="#E8986A" opacity="0.55" />
      <!-- waterfall -->
      <polygon points="392,206 406,199 406,276 392,284" fill="url(#ha-water)" />
      <rect x="396" y="214" width="4" height="34" fill="#FFFFFF" opacity="0.45" />
      <!-- blocky tree -->
      <rect x="346" y="96" width="12" height="64" fill="#4A1A2E" />
      <rect x="346" y="96" width="5" height="64" fill="#6A2A42" opacity="0.7" />
      <g>
        <rect x="326" y="70" width="52" height="20" rx="2" fill="#63D3A8" />
        <rect x="318" y="86" width="68" height="24" rx="2" fill="#4FBF96" />
        <rect x="332" y="52" width="40" height="22" rx="2" fill="#8FE6BD" />
        <rect x="340" y="44" width="24" height="12" rx="2" fill="#B4F2D2" />
        <rect x="322" y="106" width="14" height="12" rx="2" fill="#4FBF96" />
        <rect x="366" y="106" width="22" height="12" rx="2" fill="#3FAE89" />
        <rect x="334" y="72" width="12" height="10" fill="#A9EDC9" opacity="0.65" />
      </g>
      <!-- grass tufts -->
      <rect x="326" y="166" width="6" height="6" fill="#FFE9C9" opacity="0.8" />
      <rect x="420" y="172" width="6" height="6" fill="#FFD1A6" opacity="0.7" />
    </g>

    <!-- sparkles -->
    <g fill="#FFF6E8">
      <path d="M250 84l2.2 6.4 6.4 2.2-6.4 2.2L250 101l-2.2-6.2-6.4-2.2 6.4-2.2L250 84z" opacity="0.9" />
      <path d="M486 78l1.5 4.3 4.3 1.5-4.3 1.5L486 90l-1.5-4.7-4.3-1.5 4.3-1.5L486 78z" opacity="0.7" />
      <circle cx="322" cy="58" r="2" opacity="0.8" />
      <circle cx="452" cy="202" r="2.4" opacity="0.7" />
      <circle cx="286" cy="196" r="1.8" opacity="0.55" />
      <circle cx="418" cy="36" r="1.8" opacity="0.7" />
    </g>

    <!-- birds -->
    <g fill="none" stroke="#5A2134" stroke-width="2.4" stroke-linecap="round" opacity="0.55">
      <path d="M196 118c6-6 10-6 15 0 5-6 9-6 15 0" />
      <path d="M232 140c4-4 7-4 10 0 3-4 6-4 10 0" opacity="0.7" />
    </g>

    <!-- bottom haze -->
    <path d="M0 320V286c70-22 118-4 186 8 82 14 146-16 222-10 56 4 106 22 152 18v18H0z" fill="#7A2C3C" opacity="0.32" />
  </svg>
</template>

<style scoped>
.hero-art {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}
</style>
