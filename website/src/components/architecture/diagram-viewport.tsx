"use client";

import { Hand, Minus, Plus, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

const contentWidth = 960;
const contentHeight = 460;
const maxScale = 2.5;
const doubleTapMilliseconds = 300;

type View = {
  scale: number;
  x: number;
  y: number;
  fitScale: number;
};

type Point = {
  x: number;
  y: number;
};

export function DiagramViewport({ children }: { children: React.ReactNode }) {
  const frameRef = useRef<HTMLDivElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const view = useRef<View>({
    scale: 1,
    x: 0,
    y: 0,
    fitScale: 1,
  });
  const pointers = useRef(new Map<number, Point>());
  const lastTap = useRef<{ time: number; point: Point } | null>(null);
  const [isPannable, setIsPannable] = useState(false);
  const [isZoomed, setIsZoomed] = useState(false);
  const [hasInteracted, setHasInteracted] = useState(false);
  const [isDragging, setIsDragging] = useState(false);

  function frameSize() {
    const frame = frameRef.current;
    return {
      width: frame?.clientWidth ?? contentWidth,
      height: frame?.clientHeight ?? contentHeight,
    };
  }

  function applyView() {
    const { width, height } = frameSize();
    const current = view.current;
    current.scale = Math.min(maxScale, Math.max(current.fitScale, current.scale));
    const scaledWidth = contentWidth * current.scale;
    const scaledHeight = contentHeight * current.scale;
    current.x =
      scaledWidth <= width ? (width - scaledWidth) / 2 : Math.min(0, Math.max(width - scaledWidth, current.x));
    current.y =
      scaledHeight <= height ? (height - scaledHeight) / 2 : Math.min(0, Math.max(height - scaledHeight, current.y));
    if (contentRef.current) {
      contentRef.current.style.transform = `translate(${current.x}px, ${current.y}px) scale(${current.scale})`;
    }
    setIsZoomed(current.scale > current.fitScale * 1.02);
  }

  function fitView() {
    const { width } = frameSize();
    const fitScale = width / contentWidth;
    view.current = {
      scale: fitScale,
      x: 0,
      y: 0,
      fitScale,
    };
    applyView();
  }

  function zoomAt(factor: number, focus: Point) {
    const current = view.current;
    const nextScale = Math.min(maxScale, Math.max(current.fitScale, current.scale * factor));
    const ratio = nextScale / current.scale;
    current.x = focus.x - (focus.x - current.x) * ratio;
    current.y = focus.y - (focus.y - current.y) * ratio;
    current.scale = nextScale;
    applyView();
  }

  function zoomAtCenter(factor: number) {
    const { width, height } = frameSize();
    zoomAt(factor, {
      x: width / 2,
      y: height / 2,
    });
  }

  function framePoint(event: React.PointerEvent): Point {
    const box = frameRef.current?.getBoundingClientRect();
    return {
      x: event.clientX - (box?.left ?? 0),
      y: event.clientY - (box?.top ?? 0),
    };
  }

  function handlePointerDown(event: React.PointerEvent) {
    if (!isPannable) {
      return;
    }
    const point = framePoint(event);
    pointers.current.set(event.pointerId, point);
    setHasInteracted(true);
    setIsDragging(true);
    if (pointers.current.size !== 1) {
      return;
    }
    const previousTap = lastTap.current;
    const isDoubleTap =
      previousTap !== null &&
      event.timeStamp - previousTap.time < doubleTapMilliseconds &&
      Math.hypot(point.x - previousTap.point.x, point.y - previousTap.point.y) < 30;
    lastTap.current = isDoubleTap ? null : { time: event.timeStamp, point };
    if (isDoubleTap) {
      if (view.current.scale > view.current.fitScale * 1.02) {
        fitView();
      } else {
        zoomAt(2.2, point);
      }
    }
  }

  function handlePointerMove(event: React.PointerEvent) {
    const previous = pointers.current.get(event.pointerId);
    if (!isPannable || !previous) {
      return;
    }
    const point = framePoint(event);
    if (pointers.current.size === 1) {
      pointers.current.set(event.pointerId, point);
      if (view.current.scale > view.current.fitScale * 1.02) {
        view.current.x += point.x - previous.x;
        view.current.y += point.y - previous.y;
        applyView();
      }
      return;
    }
    const otherEntry = [...pointers.current.entries()].find(([pointerId]) => pointerId !== event.pointerId);
    pointers.current.set(event.pointerId, point);
    if (!otherEntry) {
      return;
    }
    const other = otherEntry[1];
    const previousDistance = Math.hypot(previous.x - other.x, previous.y - other.y);
    const distance = Math.hypot(point.x - other.x, point.y - other.y);
    const previousMiddle = {
      x: (previous.x + other.x) / 2,
      y: (previous.y + other.y) / 2,
    };
    const middle = {
      x: (point.x + other.x) / 2,
      y: (point.y + other.y) / 2,
    };
    view.current.x += middle.x - previousMiddle.x;
    view.current.y += middle.y - previousMiddle.y;
    if (previousDistance > 0) {
      zoomAt(distance / previousDistance, middle);
      return;
    }
    applyView();
  }

  function handlePointerEnd(event: React.PointerEvent) {
    pointers.current.delete(event.pointerId);
    if (pointers.current.size === 0) {
      setIsDragging(false);
    }
  }

  useEffect(() => {
    const smallScreen = window.matchMedia("(max-width: 767px)");
    const updatePannable = () => {
      setIsPannable(smallScreen.matches);
    };
    updatePannable();
    smallScreen.addEventListener("change", updatePannable);
    return () => {
      smallScreen.removeEventListener("change", updatePannable);
    };
  }, []);

  useEffect(() => {
    const frame = frameRef.current;
    if (!isPannable || !frame) {
      if (contentRef.current) {
        contentRef.current.style.transform = "";
      }
      setIsZoomed(false);
      return;
    }
    fitView();
    const observer = new ResizeObserver(() => {
      fitView();
    });
    observer.observe(frame);
    return () => {
      observer.disconnect();
    };
  }, [isPannable]);

  return (
    <div
      ref={frameRef}
      className={cn(
        "relative",
        isPannable ? "h-[min(55vh,280px)] overflow-hidden rounded-xl border bg-background/60 select-none" : "",
        isPannable && isZoomed ? (isDragging ? "cursor-grabbing" : "cursor-grab") : "",
      )}
      style={isPannable ? { touchAction: isZoomed ? "none" : "pan-y" } : undefined}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerEnd}
      onPointerCancel={handlePointerEnd}
      onPointerLeave={handlePointerEnd}
    >
      <div
        ref={contentRef}
        className={isPannable ? "absolute top-0 left-0 origin-top-left" : "aspect-[960/460] w-full"}
        style={isPannable ? { width: contentWidth, height: contentHeight } : undefined}
      >
        {children}
      </div>

      {isPannable ? (
        <>
          <div
            className="absolute top-2 right-2 flex gap-1"
            onPointerDown={(event) => {
              event.stopPropagation();
            }}
          >
            <Button variant="outline" size="icon-sm" aria-label="Zoom in" onClick={() => zoomAtCenter(1.4)}>
              <Plus />
            </Button>
            <Button
              variant="outline"
              size="icon-sm"
              aria-label="Zoom out"
              disabled={!isZoomed}
              onClick={() => zoomAtCenter(1 / 1.4)}
            >
              <Minus />
            </Button>
            <Button variant="outline" size="icon-sm" aria-label="Show the whole diagram" disabled={!isZoomed} onClick={fitView}>
              <RotateCcw />
            </Button>
          </div>
          {hasInteracted ? null : (
            <div className="pointer-events-none absolute inset-x-0 bottom-3 flex justify-center">
              <span className="flex items-center gap-1.5 rounded-full bg-ink/85 px-3 py-1.5 text-xs font-medium text-white shadow-sm">
                <Hand className="size-3.5" />
                Pinch to zoom, drag to move
              </span>
            </div>
          )}
        </>
      ) : null}
    </div>
  );
}
