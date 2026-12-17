import Sortable from 'sortablejs'
import { onBeforeUnmount, onMounted, type Ref } from 'vue'

export function useSorting(element: Ref<HTMLElement | null>, commit: (from: number, to: number) => void) {
  let sortable: Sortable | undefined
  onMounted(() => {
    if (!element.value) return
    sortable = Sortable.create(element.value, {
      handle: '.drag-handle', draggable: '.sortable-item', animation: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 150,
      ghostClass: 'sort-ghost',
      onMove(event) { return event.dragged.dataset.pin === event.related.dataset.pin },
      onEnd({ item, from, oldIndex, newIndex, oldDraggableIndex, newDraggableIndex }) {
        if (oldIndex === newIndex || oldIndex == null || oldDraggableIndex == null || newDraggableIndex == null) return
        // Vue owns the keyed DOM. Restore the physical nodes before updating reactive order.
        const siblings = [...from.children].filter(child => child !== item)
        from.insertBefore(item, siblings[oldIndex] ?? null)
        commit(oldDraggableIndex, newDraggableIndex)
      },
    })
  })
  onBeforeUnmount(() => sortable?.destroy())
}

export function scrollFilters(event: WheelEvent) {
  const list = event.currentTarget as HTMLElement
  if (list.scrollWidth > list.clientWidth && event.deltaY) {
    list.scrollLeft += event.deltaY
    event.preventDefault()
  }
}
