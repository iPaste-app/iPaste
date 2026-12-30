<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef } from "vue";
import { Pencil, Plus, Trash2 } from "lucide-vue-next";
import { t } from "../i18n";
import { ipasteApi } from "../lib/ipasteApi";
import type { PrivacyKeyword, PrivacyRules } from "../types";
import SettingsSelect from "./SettingsSelect.vue";
import SettingsSwitch from "./SettingsSwitch.vue";

const builtins = computed(() => [
  { key: "apiKeys", hint: "sk-… · OpenAI · Claude · Gemini · DeepSeek" },
  { key: "tokens", hint: "GitHub · GitLab · JWT · Bearer" },
  { key: "sensitive", hint: t("privacy.sensitiveHint") },
  { key: "credentials", hint: t("privacy.credentialsHint") },
  { key: "privateKeys", hint: "SSH · RSA · PGP" },
  { key: "randomPasswords", hint: t("privacy.randomHint") },
  { key: "codes", hint: t("privacy.codesHint") },
] as const);
const modes = ["contains", "startsWith", "endsWith"] as const;
const modeOptions = computed(() => modes.map(value => ({ value, label: t(`privacy.${value}`) })));
const rules = shallowRef<PrivacyRules>();
const busy = ref(false);
const failed = ref(false);
const draft = ref<{ index: number; rule: PrivacyKeyword }>();
const deleting = ref<number>();
const keyword = ref<HTMLInputElement>();
const addButton = ref<HTMLButtonElement>();
const duplicate = computed(() => {
  const edit = draft.value;
  if (!edit || !rules.value) return false;
  const keyword = edit.rule.value.trim().toLowerCase();
  return rules.value.custom.some((rule, index) =>
    index !== edit.index && rule.mode === edit.rule.mode && rule.value.toLowerCase() === keyword,
  );
});

async function load() {
  failed.value = false;
  try {
    rules.value = await ipasteApi.privacyRules();
  } catch {
    failed.value = true;
  }
}
onMounted(load);

async function save(change: Partial<PrivacyRules>) {
  if (!rules.value || busy.value) return false;
  busy.value = true;
  failed.value = false;
  try {
    rules.value = await ipasteApi.updatePrivacyRules({ ...rules.value, ...change });
    return true;
  } catch {
    failed.value = true;
    return false;
  } finally {
    busy.value = false;
  }
}

async function editRule(index = -1) {
  deleting.value = undefined;
  const existing = rules.value?.custom[index];
  draft.value = { index, rule: existing ? { ...existing } : { mode: "contains", value: "", enabled: true } };
  await nextTick();
  keyword.value?.focus();
}

async function closeEditor() {
  if (busy.value) return;
  draft.value = undefined;
  deleting.value = undefined;
  failed.value = false;
  await nextTick();
  addButton.value?.focus();
}

async function submitRule() {
  if (!draft.value || !rules.value || duplicate.value) return;
  const { index, rule } = draft.value;
  const value = rule.value.trim();
  if (!value) return;
  const custom = [...rules.value.custom];
  if (index < 0) custom.push({ ...rule, value });
  else custom[index] = { ...rule, value };
  if (await save({ custom })) await closeEditor();
}

async function changeRule(index: number, action: "toggle" | "delete") {
  if (!rules.value) return;
  const custom = [...rules.value.custom];
  if (action === "delete") custom.splice(index, 1);
  else custom[index] = { ...custom[index], enabled: !custom[index].enabled };
  if (await save({ custom }) && action === "delete") await closeEditor();
}
</script>

<template>
  <div class="settings-section privacy-settings">
    <p v-if="failed" class="settings-message settings-message-error sticky top-0 z-10" role="alert">
      {{ t(rules ? "privacy.saveError" : "privacy.loadError") }}
      <button v-if="!rules" class="permission-link" type="button" @click="load">{{ t("settings.retry") }}</button>
    </p>
    <template v-if="rules">
      <section class="settings-panel">
        <h2 class="settings-group-heading mb-2">{{ t("privacy.builtins") }}</h2>
        <div v-for="item in builtins" :key="item.key" class="privacy-row">
          <div class="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-3 gap-y-0.5 wrap-anywhere">
            <span class="text-[13px] text-slate-800">{{ t(`privacy.${item.key}`) }}</span>
            <span class="text-xs text-slate-500">{{ item.hint }}</span>
          </div>
          <SettingsSwitch :enabled="rules[item.key]" :busy="busy" :label="t(`privacy.${item.key}`)"
            @toggle="save({ [item.key]: !rules[item.key] })" />
        </div>
      </section>

      <section class="settings-panel" @keydown.esc.stop="closeEditor">
        <div class="flex flex-wrap items-center justify-between gap-2 pb-2">
          <h2 class="settings-group-heading">{{ t("privacy.custom") }}</h2>
          <button v-if="!draft" ref="addButton" type="button" class="permission-link"
            :disabled="busy" @click="editRule()">
            <Plus class="size-4" aria-hidden="true" />{{ t("privacy.add") }}
          </button>
        </div>
        <form v-if="draft" class="flex flex-wrap items-center gap-2 pb-3" @submit.prevent="submitRule">
          <SettingsSelect
            v-model="draft.rule.mode"
            :options="modeOptions"
            :label="t('privacy.condition')"
            :disabled="busy"
            compact
          />
          <input ref="keyword" v-model="draft.rule.value" class="privacy-control min-w-0 flex-[1_1_13rem]" maxlength="256"
            :disabled="busy" :placeholder="t('privacy.keyword')" :aria-label="t('privacy.keyword')"
            :aria-invalid="duplicate" autocomplete="off" spellcheck="false" />
          <div class="settings-action-row">
            <button type="button" class="settings-action-button" :disabled="busy" @click="closeEditor">{{ t("common.cancel") }}</button>
            <button type="submit" class="settings-action-button settings-action-button-primary"
              :disabled="busy || !draft.rule.value.trim() || duplicate">{{ t("common.save") }}</button>
          </div>
          <p v-if="duplicate" class="w-full text-xs text-red-700" role="alert">{{ t("privacy.duplicate") }}</p>
        </form>
        <div v-for="(rule, index) in rules.custom" :key="`${rule.mode}:${rule.value}`" class="privacy-row">
          <span class="min-w-0 flex-1 wrap-anywhere text-sm text-slate-800">{{ t(`privacy.${rule.mode}`) }} <bdi>“{{ rule.value }}”</bdi></span>
          <div v-if="deleting === index" class="settings-action-row">
            <button type="button" class="settings-action-button" :disabled="busy" @click="closeEditor">{{ t("common.cancel") }}</button>
            <button type="button" class="settings-action-button settings-action-button-danger" :disabled="busy"
              @click="changeRule(index, 'delete')">{{ t("common.confirmDelete") }}</button>
          </div>
          <template v-else>
            <button type="button" class="icon-button" :title="t('common.edit')" :aria-label="t('common.edit')"
              :disabled="busy || !!draft" @click="editRule(index)"><Pencil class="size-4" /></button>
            <button type="button" class="icon-button danger" :title="t('common.delete')" :aria-label="t('common.delete')"
              :disabled="busy || !!draft" @click="deleting = index"><Trash2 class="size-4" /></button>
            <SettingsSwitch :enabled="rule.enabled" :busy="busy || !!draft" :label="`${t(`privacy.${rule.mode}`)} ${rule.value}`"
              @toggle="changeRule(index, 'toggle')" />
          </template>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.privacy-settings .permission-link { margin-top: 0; }
.privacy-settings { padding-top: 22px; gap: 20px; }
.privacy-row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-height: 51px;
  padding-block: 10px;
}
.privacy-row + .privacy-row { border-top: 1px solid var(--settings-line); }
@media (max-height: 490px) {
  .privacy-settings { padding-top: 16px; gap: 14px; }
  .privacy-row { min-height: 45px; }
}
.privacy-control {
  max-width: 100%;
  height: 2.25rem;
  border: 1px solid #cbd5e1;
  border-radius: 6px;
  padding-inline: 0.625rem;
  font-size: 0.875rem;
  color: #1e293b;
  background-color: white;
}
.privacy-control:focus-visible { outline: 2px solid var(--theme-accent); }
</style>
