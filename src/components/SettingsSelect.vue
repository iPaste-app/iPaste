<script setup lang="ts" generic="T extends string">
import { Check, ChevronDown } from "lucide-vue-next";
import { computed, nextTick, onMounted, onUnmounted, ref, useId } from "vue";

const props = defineProps<{
  modelValue: T;
  options: readonly { value: T; label: string; lang?: string }[];
  label: string;
  disabled?: boolean;
  compact?: boolean;
}>();
const emit = defineEmits<{ "update:modelValue": [value: T] }>();

const root = ref<HTMLElement | null>(null);
const trigger = ref<HTMLButtonElement | null>(null);
const optionRefs = new Map<T, HTMLButtonElement>();
const isOpen = ref(false);
const opensUp = ref(false);
const activeIndex = ref(0);
const listboxId = useId();
const labelId = `${listboxId}-label`;
const valueId = `${listboxId}-value`;

const selectedIndex = computed(() => props.options.findIndex((option) => option.value === props.modelValue));
const selectedOption = computed(() => props.options[selectedIndex.value] ?? props.options[0]);

onMounted(() => {
  document.addEventListener("pointerdown", handleDocumentPointerDown);
});

onUnmounted(() => {
  document.removeEventListener("pointerdown", handleDocumentPointerDown);
});

function setOptionRef(element: unknown, value: T) {
  if (element instanceof HTMLButtonElement) optionRefs.set(value, element);
  else optionRefs.delete(value);
}

function focusOption(index: number) {
  activeIndex.value = index;
  void nextTick(() => {
    const option = props.options[activeIndex.value];
    if (isOpen.value && option) optionRefs.get(option.value)?.focus();
  });
}

function openMenu() {
  if (props.disabled || !props.options.length) return;
  const container = root.value?.closest(".settings-content");
  if (container && root.value) {
    const bounds = container.getBoundingClientRect();
    const rect = root.value.getBoundingClientRect();
    opensUp.value = rect.top - bounds.top > bounds.bottom - rect.bottom;
  }
  isOpen.value = true;
  focusOption(Math.max(selectedIndex.value, 0));
}

function closeMenu(focusTrigger = false) {
  isOpen.value = false;
  if (focusTrigger) {
    void nextTick(() => trigger.value?.focus());
  }
}

function toggleMenu() {
  if (isOpen.value) {
    closeMenu();
  } else {
    openMenu();
  }
}

function chooseOption(value: T) {
  if (value !== props.modelValue) {
    emit("update:modelValue", value);
  }
  closeMenu(true);
}

function moveActive(step: number) {
  if (!props.options.length) return;
  focusOption((activeIndex.value + step + props.options.length) % props.options.length);
}

function handleTriggerKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    openMenu();
    return;
  }

  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    toggleMenu();
  }
}

function handleOptionKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown") {
    event.preventDefault();
    moveActive(1);
    return;
  }

  if (event.key === "ArrowUp") {
    event.preventDefault();
    moveActive(-1);
    return;
  }

  if (event.key === "Home") {
    event.preventDefault();
    focusOption(0);
    return;
  }

  if (event.key === "End") {
    event.preventDefault();
    focusOption(props.options.length - 1);
    return;
  }

  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    closeMenu(true);
  }
}

function handleFocusOut(event: FocusEvent) {
  const nextTarget = event.relatedTarget;
  if (nextTarget instanceof Node && root.value?.contains(nextTarget)) return;
  closeMenu();
}

function handleDocumentPointerDown(event: PointerEvent) {
  const target = event.target;
  if (target instanceof Node && root.value?.contains(target)) return;
  closeMenu();
}
</script>

<template>
  <div
    ref="root"
    class="settings-select"
    :class="{ 'settings-select-open': isOpen, 'settings-select-up': opensUp, 'settings-select-compact': compact }"
    @focusout="handleFocusOut"
  >
    <button
      ref="trigger"
      type="button"
      class="settings-select-trigger"
      :disabled="disabled"
      :aria-labelledby="`${labelId} ${valueId}`"
      aria-haspopup="listbox"
      :aria-expanded="isOpen"
      :aria-controls="isOpen ? listboxId : undefined"
      @click="toggleMenu"
      @keydown="handleTriggerKeydown"
    >
      <span :id="labelId" class="sr-only">{{ label }}</span>
      <span :id="valueId" class="settings-select-value" :lang="selectedOption?.lang">{{ selectedOption?.label }}</span>
      <ChevronDown class="settings-select-chevron size-4" aria-hidden="true" />
    </button>

    <Transition name="settings-select-popover">
      <div v-if="isOpen" :id="listboxId" class="settings-select-menu subtle-scrollbar" role="listbox" :aria-label="label">
        <button
          v-for="(option, index) in options"
          :id="`${listboxId}-option-${index}`"
          :key="option.value"
          :ref="(element) => setOptionRef(element, option.value)"
          type="button"
          class="settings-select-option"
          :class="{
            'settings-select-option-active': activeIndex === index,
            'settings-select-option-selected': modelValue === option.value,
          }"
          role="option"
          :tabindex="activeIndex === index ? 0 : -1"
          :aria-selected="modelValue === option.value"
          @click="chooseOption(option.value)"
          @keydown="handleOptionKeydown"
          @focus="activeIndex = index"
        >
          <span :lang="option.lang">{{ option.label }}</span>
          <Check v-if="modelValue === option.value" class="size-4" aria-hidden="true" />
        </button>
      </div>
    </Transition>
  </div>
</template>
