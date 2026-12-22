<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { glyph } from "../glyphs";
import { controlGlyph } from "../controls/glyphs";
import { docApi } from "../../documents/api";
import type { Category } from "../../types";
import { tr } from "../text";

type Destination = { id: string; name: string; color?: string; detail?: string };
const props = defineProps<{ mode: "category" | "document"; busy: boolean }>();
const emit = defineEmits<{ save: [id: string, categoryName?: string] }>();
const items = shallowRef<Destination[]>([]);
const field = ref<HTMLInputElement>();
const loading = ref(true);
const failed = ref(false);
const creating = ref(false);
const query = ref("");
const chosen = ref("");
const isCategory = computed(() => props.mode === "category");
const filtered = computed(() => {
  const term = query.value.trim().toLowerCase();
  return items.value.filter(item => `${item.name} ${item.detail ?? ""}`.toLowerCase().includes(term));
});
const target = computed(() => {
  if (creating.value) return query.value.trim() ? "new" : "";
  return filtered.value.some(item => item.id === chosen.value) ? chosen.value : filtered.value[0]?.id;
});
const placeholder = computed(() => creating.value ? tr("分类名称", "Category name")
  : isCategory.value ? tr("搜索分类", "Search categories") : tr("搜索轻文档", "Search documents"));

onMounted(load);
async function load() {
  loading.value = true;
  failed.value = false;
  try {
    if (isCategory.value) {
      items.value = await invoke<Category[]>("list_categories");
      creating.value = !items.value.length;
    } else {
      const [entries, folders] = await Promise.all([docApi.list("", false), docApi.folders()]);
      const names = new Map(folders.map(folder => [folder.id, folder.name]));
      items.value = [
        { id: "new", name: tr("新建轻文档", "New document") },
        ...entries.map(entry => ({
          id: entry.id,
          name: entry.title.trim() || tr("无标题", "Untitled"),
          detail: [names.get(entry.folder ?? ""), new Date(entry.updated).toLocaleDateString()].filter(Boolean).join(" · "),
        })),
      ];
      chosen.value = entries[0]?.id ?? "new";
    }
  } catch {
    failed.value = true;
  } finally {
    loading.value = false;
    await nextTick();
    field.value?.focus();
  }
}

function toggleCreate() {
  creating.value = !creating.value;
  if (!creating.value) query.value = "";
  field.value?.focus();
}

function confirm() {
  if (!props.busy && target.value) emit("save", target.value, creating.value ? query.value.trim() : undefined);
}
</script>

<template>
  <div v-if="loading" class="co-status" role="status"><controlGlyph.busy class="co-spin" :size="18" />{{ tr("正在加载…", "Loading…") }}</div>
  <div v-else-if="failed" class="co-status" role="alert">
    {{ tr("加载失败", "Could not load destinations") }}
    <button type="button" class="co-secondary" @click="load"><glyph.retake :size="14" />{{ tr("重试", "Retry") }}</button>
  </div>
  <template v-else>
    <div class="co-input">
      <glyph.category v-if="creating" :size="16" /><controlGlyph.search v-else :size="16" />
      <input ref="field" v-model="query" :aria-label="placeholder" :placeholder="placeholder" :disabled="busy"
        :maxlength="isCategory ? 40 : undefined" autocomplete="off" spellcheck="false" @keydown.enter.prevent="!$event.isComposing && confirm()" />
      <button v-if="query" type="button" class="co-icon" :disabled="busy" :aria-label="tr('清空', 'Clear')" @click="query = ''; field?.focus()"><glyph.close :size="14" /></button>
    </div>
    <div v-if="!creating" class="co-options">
      <button v-for="item in filtered" :key="item.id" type="button" class="co-option" :aria-pressed="target === item.id"
        :disabled="busy" @click="chosen = item.id" @dblclick="confirm">
        <controlGlyph.folder v-if="isCategory" :style="{ color: item.color }" :size="16" />
        <controlGlyph.newDocument v-else-if="item.id === 'new'" :size="16" /><glyph.document v-else :size="16" />
        <span>{{ item.name }}</span><small v-if="item.detail">{{ item.detail }}</small>
        <glyph.check v-if="target === item.id" :size="16" />
      </button>
      <div v-if="!filtered.length" class="co-status">{{ tr("没有匹配项", "No matches") }}</div>
    </div>
    <footer>
      <button v-if="isCategory && items.length" type="button" class="co-secondary" :disabled="busy" @click="toggleCreate">
        <glyph.category v-if="!creating" :size="15" />{{ creating ? tr("返回分类", "Back to categories") : tr("新建分类", "New category") }}
      </button>
      <button type="button" class="co-primary" :disabled="!target || busy" @click="confirm">
        <controlGlyph.busy v-if="busy" class="co-spin" :size="15" /><glyph.check v-else :size="15" />
        {{ creating ? tr("创建并保存", "Create and save") : isCategory ? tr("保存", "Save") : tr("插入", "Insert") }}
      </button>
    </footer>
  </template>
</template>
