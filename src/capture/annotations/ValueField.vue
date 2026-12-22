<script setup lang="ts">
const props = withDefaults(defineProps<{
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
}>(), { step: 1 });
const emit = defineEmits<{ change: [value: number] }>();

function commit(input: HTMLInputElement) {
  const { min, max, step, value } = props;
  const n = input.valueAsNumber;
  const rounded = min + Math.round((n - min) / step) * step;
  const next = Number.isFinite(n) ? Math.min(max, Math.max(min, rounded)) : value;
  input.value = String(next);
  if (next !== value) emit("change", next);
}
function cancel(input: HTMLInputElement) {
  input.value = String(props.value);
  input.blur();
}
</script>

<template>
  <label class="value-field">
    <slot />
    <input
      type="number" :min="min" :max="max" :step="step" :value="value" :class="{ short: max < 1000 && step === 1 }" :aria-label="label"
      @focus="($event.target as HTMLInputElement).select()"
      @change="commit($event.target as HTMLInputElement)"
      @keydown.enter.stop.prevent="($event.target as HTMLInputElement).blur()"
      @keydown.esc.stop.prevent="cancel($event.target as HTMLInputElement)"
    />
    <span v-if="unit">{{ unit }}</span>
  </label>
</template>

<style scoped>
.value-field {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 25px;
  padding: 0 6px;
  border-radius: 6px;
  background: var(--shot-hover);
  color: var(--shot-muted);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.value-field:focus-within { box-shadow: inset 0 0 0 1.5px var(--shot-key); }
.value-field input[type="number"] {
  appearance: textfield;
  padding: 0;
  border: 0;
  width: 4ch;
  background: none;
  font-size: 12px;
  font-weight: 550;
  text-align: right;
  color: var(--shot-text);
  user-select: text;
}
.value-field input.short { width: 3.25ch; }
input::-webkit-inner-spin-button, input::-webkit-outer-spin-button { appearance: none; margin: 0; }
</style>
