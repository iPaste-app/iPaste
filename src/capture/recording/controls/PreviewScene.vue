<script setup lang="ts">
import { useId } from "vue";

// Independent paint servers when both recording surfaces are mounted.
const id = useId();
</script>

<template>
  <svg viewBox="0 0 720 405" preserveAspectRatio="xMidYMid slice" aria-hidden="true" focusable="false">
    <defs>
      <linearGradient :id="`${id}-sky`" x2="0" y2="1">
        <stop stop-color="#6397ed" /><stop offset=".42" stop-color="#aecffa" />
        <stop offset=".79" stop-color="#ffdfc5" /><stop offset="1" stop-color="#ffe9c2" />
      </linearGradient>
      <radialGradient :id="`${id}-sun`">
        <stop stop-color="#fff7d1" /><stop offset=".26" stop-color="#ffdfb5" stop-opacity=".82" />
        <stop offset="1" stop-color="#ffbcb5" stop-opacity="0" />
      </radialGradient>
      <linearGradient :id="`${id}-ridge`" x2=".25" y2="1">
        <stop stop-color="#5767ac" /><stop offset="1" stop-color="#9cb7e3" />
      </linearGradient>
      <linearGradient :id="`${id}-lake`" x2="0" y2="1">
        <stop stop-color="#c4def5" /><stop offset=".45" stop-color="#7daee6" /><stop offset="1" stop-color="#3977bd" />
      </linearGradient>
      <linearGradient :id="`${id}-light`" y2="0">
        <stop stop-color="#ffe4c7" stop-opacity="0" /><stop offset=".5" stop-color="#ffe7bd" />
        <stop offset="1" stop-color="#ffe4c7" stop-opacity="0" />
      </linearGradient>
      <path :id="`${id}-pine`" d="M0 0-7 22-3 20-12 38-6 36-16 55-9 52-20 73-3 69-2 83H2L3 69 19 73 9 52 16 55 6 35 12 38 3 20 7 22Z" />
    </defs>
    <path :fill="`url(#${id}-sky)`" d="M0 0h720v286H0z" />
    <circle :fill="`url(#${id}-sun)`" cx="215" cy="147" r="211" />
    <circle cx="215" cy="147" r="34" fill="#fff9dc" />
    <path fill="#fff5eb" opacity=".4" d="m0 107 109-5 75 4-91 3L0 108Zm404-31 117-6 84 3 115-10v11L560 78Zm-193 88 94-7 99 6-118 3Z" />
    <path fill="none" stroke="#364f84" stroke-width="2.5" stroke-linecap="round" opacity=".8" d="M270 104q7-1 11 4 5-7 12-7m9-13q4-1 7 2 4-5 8-5m-59 37q4 0 7 3 3-5 8-5" />

    <path fill="#cdbbce" d="m0 186 97-52 57 52 35-10 44 23 74-40 35 21 68-44 67 48 124-24 119-34v149H0Z" />
    <path :fill="`url(#${id}-ridge)`" d="m0 153 67-35 46 42 14-4 68 51 36-8 38 18 95-44 26 3 55-45 14 4 52-47 43 42 10-5 40 40 55-39 61 28v125H0Z" />
    <path fill="#ffe2d2" d="m324 201 40-28 26 3 55-45 14 4 52-47-23 49-15 4-29 32-9-12-30 31-26-4Z" />
    <path fill="#f2f4fc" d="m511 88 43 42 10-5 40 40-29-12-9-14-9 11-24-28-2 16-16-24-23 42-15 2 10-15Z" />
    <path fill="#6d88c7" d="m511 119-3 34-23 8-11 17-49 28 72-14 38 18 62-25-43 6-27-35Z" />
    <path fill="#a8b8e2" d="m67 118 46 42 14-4 68 51-50-24-16-18-6 8-33-22Z" />
    <path fill="#607fc0" d="M0 169q85-16 186 47l29 5 23-6 99 31 92-30 31 2 155-50 105-57v168H0Z" />
    <path fill="#3e65a7" d="M0 177q55-4 122 38l98 25 39 25 70 15H0Zm720-24-81 36-36 7-71 38-82 14-62 31h332Z" />
    <path :fill="`url(#${id}-lake)`" d="M0 275h720v130H0z" />
    <path :fill="`url(#${id}-light)`" opacity=".9" d="M140 275h150l59 130H81Z" />
    <path fill="#406bb3" opacity=".35" d="m0 275 329 4-89 9 63 1-105 12-53 30L0 352Zm720 0H388l69 6-35 4 108 5-65 12 91 17 164 30Z" />
    <path fill="none" stroke-linecap="round" stroke="#fff7d9" stroke-width="3" opacity=".85" d="M168 278h148m-111 5h41m-81 6h53m7 5h57m-124 5h84m-32 9h49m-117 8h80m-22 16h63m-112 17h40m27 7h36" />
    <path fill="none" stroke="#d7e8ff" stroke-linecap="round" stroke-width="2" opacity=".65" d="M342 292h54m35 6h78m-210 10h123m-56 17h34m32 9h75m-212 6h43m29 22h149m-235 20h74" />
    <g fill="#254980">
      <path d="M0 214q83 8 145 45l108 17H0Zm720-19-127 50-97 22-33 10h257Z" />
      <use v-for="n in 23" :key="n" :href="`#${id}-pine`" :transform="`translate(${725 - n * 9} ${180 + n * 3}) scale(${.55 - n % 4 * .05})`" />
    </g>
    <g fill="#173662">
      <path d="M0 278q84 12 109 59l83 35 141 33H0Zm720-25-90 44-35 44-80 11-106 53h311Z" />
      <use :href="`#${id}-pine`" transform="translate(18 155) scale(2)" />
      <use :href="`#${id}-pine`" transform="translate(66 212) scale(1.6)" />
      <use :href="`#${id}-pine`" transform="translate(99 256) scale(1.2)" />
      <use :href="`#${id}-pine`" transform="translate(144 311) scale(.75)" />
      <use :href="`#${id}-pine`" transform="translate(583 283) scale(1.1)" />
      <use :href="`#${id}-pine`" transform="translate(627 194) scale(1.7)" />
      <use :href="`#${id}-pine`" transform="translate(653 232) scale(1.4)" />
      <use :href="`#${id}-pine`" transform="translate(697 116) scale(2.6)" />
    </g>
  </svg>
</template>

<style scoped>
svg { display: block; width: 100%; height: 100%; }
@media (prefers-color-scheme: dark) { svg { filter: saturate(.93) brightness(.82); } }
</style>
