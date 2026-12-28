import { placeTooltip, tooltipWidth, type TooltipViewport } from "./tooltipPlacement.ts";

const TOOLTIP_SELECTOR = "[data-tooltip], [data-tooltip-overflow]";
let viewport: TooltipViewport | undefined;
export function setTooltipViewport(next?: TooltipViewport) {
  viewport = next;
  hideTooltip();
}

let installed = false;
let activeTooltipTarget: HTMLElement | null = null;
let tooltipElement: HTMLDivElement | null = null;
let tooltipTextElement: HTMLDivElement | null = null;
let tooltipArrowElement: HTMLDivElement | null = null;

export function installTooltipOverflowGuard() {
  if (installed) return;
  installed = true;

  window.addEventListener("blur", hideTooltip);
  document.addEventListener("pointerdown", hideTooltip, true);
  document.addEventListener("pointerover", handleTooltipEnter, true);
  document.addEventListener("pointermove", handleTooltipMove, true);
  document.addEventListener("pointerout", handleTooltipLeave, true);
  document.addEventListener("mouseover", handleTooltipEnter, true);
  document.addEventListener("mouseout", handleTooltipLeave, true);
  document.addEventListener("focusin", handleTooltipEnter, true);
  document.addEventListener("focusout", handleTooltipLeave, true);
  window.addEventListener("resize", updateActiveTooltipAlignment);
  window.addEventListener("scroll", updateActiveTooltipAlignment, true);
}

export function dismissTooltipWithin(container: HTMLElement | null) {
  if (activeTooltipTarget && container?.contains(activeTooltipTarget)) hideTooltip();
}

function handleTooltipEnter(event: Event) {
  const target = tooltipTargetFromEvent(event);
  if (!target) return;
  // Pressing a dock button opens its inspector. Don't cover the new controls
  // with a tooltip resurrected by the mouse-induced focus event.
  if (event.type === "focusin" && (viewport || target.closest(".shot-root")) && !target.matches(":focus-visible")) return;

  activeTooltipTarget = target;
  updateTooltipAlignment(target);
}

function handleTooltipMove(event: Event) {
  if (!document.body.classList.contains("ipaste-preserve-current-app")) return;

  const target = tooltipTargetFromEvent(event);
  if (!target) {
    if (activeTooltipTarget) hideTooltip();
    return;
  }

  if (target === activeTooltipTarget && tooltipTextElement?.textContent === tooltipTextFor(target)) return;
  activeTooltipTarget = target;
  updateTooltipAlignment(target);
}

function handleTooltipLeave(event: Event) {
  const target = tooltipTargetFromEvent(event);
  if (!target || target !== activeTooltipTarget) return;

  const relatedTarget = "relatedTarget" in event ? event.relatedTarget : null;
  if (relatedTarget instanceof Node && target.contains(relatedTarget)) return;

  hideTooltip();
}

function updateActiveTooltipAlignment() {
  if (!activeTooltipTarget || !document.contains(activeTooltipTarget)) {
    hideTooltip();
    return;
  }

  updateTooltipAlignment(activeTooltipTarget);
}

function tooltipTargetFromEvent(event: Event) {
  const target = event.target;
  if (!(target instanceof Element)) return null;
  return target.closest<HTMLElement>(TOOLTIP_SELECTOR);
}

function updateTooltipAlignment(target: HTMLElement) {
  const placement = target.closest<HTMLElement>("[data-tooltip-placement]")?.dataset.tooltipPlacement;
  if (placement === "none") return hideTooltip();
  const tooltipText = tooltipTextFor(target);
  const view = viewport ?? {
    x: 0, y: 0, width: document.documentElement.clientWidth || window.innerWidth, height: window.innerHeight, zoom: 1,
  };
  const maxWidth = tooltipWidth(view);
  if (!tooltipText || maxWidth <= 0 || view.height <= 16) return hideTooltip();

  const anchor = target.getBoundingClientRect();
  if (!anchor.width || !anchor.height) return hideTooltip();
  const { element, arrow, text } = ensureTooltipElement();
  // Use the actual localized line breaks, padding and font metrics. Reading
  // offset dimensions also avoids feeding the previous HUD transform back in.
  if (text.textContent !== tooltipText) text.textContent = tooltipText;
  element.style.setProperty("--tooltip-max-width", `${maxWidth}px`);
  const box = placeTooltip(view, anchor, element.offsetWidth, element.offsetHeight);
  if (placement === "vertical" && box.side !== "top" && box.side !== "bottom") return hideTooltip();
  element.classList.toggle("global-tooltip-above", box.side === "top");
  element.classList.toggle("global-tooltip-capture", !!viewport || !!target.closest(".shot-root"));
  element.style.setProperty("--tooltip-scale", String(box.zoom));
  element.style.setProperty("--tooltip-left", `${box.center}px`);
  element.style.setProperty("--tooltip-top", `${box.top}px`);
  arrow.hidden = box.side === "inside";
  element.style.setProperty("--tooltip-arrow-left", `${box.arrowX}px`);
  element.style.setProperty("--tooltip-arrow-top", `calc(${box.arrowY}px - 0.25rem)`);
  element.style.setProperty("--tooltip-arrow-rotation", `${box.rotation}deg`);
  element.classList.add("global-tooltip-visible");
}

function tooltipTextFor(target: HTMLElement) {
  const overflowSelector = target.dataset.tooltipOverflow;
  if (overflowSelector) {
    const label = target.querySelector<HTMLElement>(overflowSelector);
    if (label && label.scrollWidth > label.clientWidth) return label.textContent?.trim();
  }
  return target.dataset.tooltip?.trim();
}

function hideTooltip() {
  activeTooltipTarget = null;
  tooltipElement?.classList.remove("global-tooltip-visible");
}

function ensureTooltipElement() {
  if (!tooltipElement || !tooltipTextElement || !tooltipArrowElement) {
    tooltipElement = document.createElement("div");
    tooltipTextElement = document.createElement("div");
    tooltipArrowElement = document.createElement("div");

    tooltipElement.className = "global-tooltip";
    tooltipTextElement.className = "global-tooltip-text";
    tooltipArrowElement.className = "global-tooltip-arrow";
    tooltipElement.append(tooltipArrowElement, tooltipTextElement);
    document.body.append(tooltipElement);
  }

  return {
    element: tooltipElement,
    text: tooltipTextElement,
    arrow: tooltipArrowElement,
  };
}
