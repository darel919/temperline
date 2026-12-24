<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script setup lang="ts">
import { ref, useId, watch } from 'vue'
import type { Still } from '~/preview/still'

const props = defineProps<{
  before: Still | null
  after: Still | null
  aspect: number
}>()

const beforeCanvas = ref<HTMLCanvasElement | null>(null)
const afterCanvas = ref<HTMLCanvasElement | null>(null)
const frame = ref<HTMLDivElement | null>(null)
const split = ref(50)
const labelId = useId()
const KEYBOARD_STEP = 2
const dragPointer = ref<number | null>(null)

function paint(canvas: HTMLCanvasElement | null, still: Still | null): void {
  if (!canvas || !still) return
  const context = canvas.getContext('2d')
  if (!context) return
  if (canvas.width !== still.width) canvas.width = still.width
  if (canvas.height !== still.height) canvas.height = still.height
  context.drawImage(still.source, still.left, 0, still.width, still.height, 0, 0, still.width, still.height)
}

watch(
  () => props.before,
  (still) => paint(beforeCanvas.value, still),
  { flush: 'post' },
)

watch(
  () => props.after,
  (still) => paint(afterCanvas.value, still),
  { flush: 'post' },
)

function clampSplit(value: number): number {
  return Math.min(100, Math.max(0, Math.round(value)))
}

function splitFromPointer(clientX: number): void {
  const box = frame.value?.getBoundingClientRect()
  if (!box || box.width === 0) return
  split.value = clampSplit(((clientX - box.left) / box.width) * 100)
}

function onHandleDown(event: PointerEvent): void {
  dragPointer.value = event.pointerId
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  splitFromPointer(event.clientX)
}

function onHandleMove(event: PointerEvent): void {
  if (dragPointer.value !== event.pointerId) return
  splitFromPointer(event.clientX)
}

function onHandleUp(event: PointerEvent): void {
  if (dragPointer.value !== event.pointerId) return
  dragPointer.value = null
}

function onHandleKey(event: KeyboardEvent): void {
  const movement: Record<string, number> = {
    ArrowLeft: -KEYBOARD_STEP,
    ArrowDown: -KEYBOARD_STEP,
    ArrowRight: KEYBOARD_STEP,
    ArrowUp: KEYBOARD_STEP,
    PageDown: -10,
    PageUp: 10,
  }
  if (event.key === 'Home') split.value = 0
  else if (event.key === 'End') split.value = 100
  else if (event.key in movement) split.value = clampSplit(split.value + (movement[event.key] ?? 0))
  else return
  event.preventDefault()
}
</script>

<template>
  <div ref="frame" class="compare" :style="{ aspectRatio: String(aspect), '--aspect': String(aspect) }">
    <canvas ref="beforeCanvas" class="compare__layer" aria-label="Before" role="img" />
    <canvas
      ref="afterCanvas"
      class="compare__layer compare__after"
      :style="{ clipPath: `inset(0 0 0 ${split}%)` }"
      aria-label="After"
      role="img"
    />
    <span class="compare__tag compare__tag--before">Before</span>
    <span class="compare__tag compare__tag--after">After</span>
    <div
      class="divider"
      role="slider"
      tabindex="0"
      aria-orientation="horizontal"
      :aria-labelledby="labelId"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="split"
      :aria-valuetext="`${split}% of the picture shows the after side`"
      :style="{ left: `${split}%` }"
      @pointerdown="onHandleDown"
      @pointermove="onHandleMove"
      @pointerup="onHandleUp"
      @pointercancel="onHandleUp"
      @keydown="onHandleKey"
    >
      <span :id="labelId" class="sr-only">Before and after divider</span>
      <span class="divider__grip" aria-hidden="true" />
    </div>
  </div>
</template>

<style scoped>
.compare {
  position: relative;
  width: min(100cqw - 1.5rem, (100cqh - 1.5rem) * var(--aspect));
  overflow: hidden;
  border-radius: 0.375rem;
  background: #000;
  user-select: none;
}

.compare__layer {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.compare__after {
  z-index: 1;
}

.compare__tag {
  position: absolute;
  top: 0.6rem;
  z-index: 2;
  padding: 0.2rem 0.55rem;
  border-radius: 6px;
  background: rgb(0 0 0 / 0.65);
  color: #fff;
  font-size: 0.85rem;
  font-weight: 600;
}

.compare__tag--before {
  left: 0.6rem;
}

.compare__tag--after {
  right: 0.6rem;
}

.divider {
  position: absolute;
  top: 0;
  bottom: 0;
  z-index: 3;
  width: var(--target);
  margin-left: calc(var(--target) / -2);
  cursor: ew-resize;
  touch-action: none;
}

.divider::before {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 50%;
  width: 2px;
  margin-left: -1px;
  background: #fff;
}

.divider__grip {
  position: absolute;
  top: 50%;
  left: 50%;
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  transform: translate(-50%, -50%);
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 2px 8px rgb(0 0 0 / 0.5);
}

.divider__grip::before {
  content: '‹ ›';
  color: #111214;
  font-weight: 800;
  line-height: 1;
}

.divider:focus-visible {
  outline-offset: -4px;
}
</style>
