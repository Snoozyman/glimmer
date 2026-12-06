<script setup lang="ts">
import { nextTick, shallowRef, useTemplateRef } from 'vue'

/** A light's name that turns into a text field when clicked. */
const { name } = defineProps<{
  name: string | null
  /** Shown when the light has no name, such as its IP. */
  fallback: string
}>()

const emit = defineEmits<{ rename: [name: string | null] }>()

const editing = shallowRef(false)
const draft = shallowRef('')
const input = useTemplateRef<HTMLInputElement>('input')

function start() {
  draft.value = name ?? ''
  editing.value = true
  nextTick(() => input.value?.select())
}

function commit() {
  if (!editing.value) return
  editing.value = false
  const next = draft.value.trim() || null
  if (next !== name) emit('rename', next)
}

function cancel() {
  editing.value = false
}
</script>

<template>
  <input
    v-if="editing"
    ref="input"
    v-model="draft"
    class="name-input"
    type="text"
    maxlength="64"
    aria-label="Light name"
    :placeholder="fallback"
    @keydown.enter.prevent="commit"
    @keydown.esc.prevent="cancel"
    @blur="commit"
  />
  <button v-else class="name" type="button" title="Rename" @click="start">
    <span class="name-text">{{ name ?? fallback }}</span>
    <svg class="pencil" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M11.5 2.5l2 2L6 12H4v-2l7.5-7.5z"
        fill="none"
        stroke="currentColor"
        stroke-width="1.4"
        stroke-linejoin="round"
      />
    </svg>
  </button>
</template>

<style scoped>
.name,
.name-input {
  max-width: 100%;
  font: inherit;
  font-size: 16px;
  font-weight: 600;
  color: var(--text-h);
}
.name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  padding: 0;
  border: none;
  background: none;
  cursor: text;
  text-align: left;
}
.name-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pencil {
  flex: none;
  width: 14px;
  height: 14px;
  color: var(--text);
  opacity: 0;
  transition: opacity 0.15s;
}
.name:hover .pencil,
.name:focus-visible .pencil {
  opacity: 1;
}
.name-input {
  width: 100%;
  padding: 2px 6px;
  border: 1px solid var(--accent-border);
  border-radius: 6px;
  background: var(--bg);
}
@media (pointer: coarse) {
  .name,
  .name-input {
    min-height: 44px;
  }
  .pencil {
    opacity: 0.6;
  }
}
</style>
