"use client";

import { Bell, ChevronLeft, ChevronRight, MessageSquare, MousePointerClick, Pause, Play, RotateCcw } from "lucide-react";
import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import {
  cases,
  connections,
  containers,
  diagramCaption,
  diagramDescription,
  iconPaths,
  legend,
  tiles,
  type TileCategory,
} from "@/components/architecture/diagram-data";
import { DiagramViewport } from "@/components/architecture/diagram-viewport";
import { SectionHeading } from "@/components/section-heading";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

const categoryColors: Record<TileCategory, string> = {
  external: "#8a8f9c",
  process: "#e5484d",
  screen: "#d99a1e",
  file: "#1f2430",
};

const idleCaption = "Pick a case to see it run end to end.";

const caseIcons = [Bell, MessageSquare];

const tileSize = 40;

export function Architecture() {
  const isReducedMotion = useReducedMotion() ?? false;
  const [caseIndex, setCaseIndex] = useState(-1);
  const [stepIndex, setStepIndex] = useState(-1);
  const [isPlaying, setIsPlaying] = useState(false);
  const [hasArrived, setHasArrived] = useState(false);
  const [isDotVisible, setIsDotVisible] = useState(false);
  const [runId, setRunId] = useState(0);
  const shouldTravel = useRef(false);
  const pathRefs = useRef<Record<string, SVGPathElement | null>>({});
  const dotRef = useRef<SVGCircleElement>(null);

  const steps = caseIndex < 0 ? [] : cases[caseIndex].steps;
  const currentStep = steps[stepIndex];
  const isAtEnd = caseIndex >= 0 && stepIndex >= steps.length - 1;
  const litIds = litElementIds(steps, stepIndex, hasArrived);
  const arrivedTile = hasArrived && currentStep ? tileForConnection(currentStep.conn) : null;

  function goTo(nextCaseIndex: number, nextStepIndex: number, isTravelling: boolean, isAutoPlaying: boolean) {
    shouldTravel.current = isTravelling && !isReducedMotion;
    setCaseIndex(nextCaseIndex);
    setStepIndex(nextStepIndex);
    setIsPlaying(isAutoPlaying);
    setHasArrived(false);
    setRunId((previousRunId) => previousRunId + 1);
  }

  function showAll() {
    setCaseIndex(-1);
    setStepIndex(-1);
    setIsPlaying(false);
    setHasArrived(false);
    setIsDotVisible(false);
  }

  function togglePlay() {
    if (caseIndex < 0) {
      goTo(0, 0, true, true);
      return;
    }
    if (isPlaying) {
      goTo(caseIndex, stepIndex, false, false);
      return;
    }
    goTo(caseIndex, isAtEnd ? 0 : stepIndex + 1, true, true);
  }

  useEffect(() => {
    if (caseIndex < 0 || stepIndex < 0) {
      return;
    }
    const path = pathRefs.current[cases[caseIndex].steps[stepIndex].conn];
    const dot = dotRef.current;
    if (!shouldTravel.current || !path || !dot) {
      setIsDotVisible(false);
      setHasArrived(true);
      return;
    }
    const pathLength = path.getTotalLength();
    const duration = Math.max(500, Math.min(1400, pathLength * 5));
    let startTime: number | null = null;
    let frame = 0;
    setIsDotVisible(true);
    const tick = (now: number) => {
      startTime ??= now;
      const progress = Math.min(1, (now - startTime) / duration);
      const point = path.getPointAtLength(pathLength * progress);
      dot.setAttribute("cx", String(point.x));
      dot.setAttribute("cy", String(point.y));
      if (progress < 1) {
        frame = requestAnimationFrame(tick);
        return;
      }
      setIsDotVisible(false);
      setHasArrived(true);
    };
    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [runId]);

  useEffect(() => {
    if (!isPlaying || !hasArrived) {
      return;
    }
    if (isAtEnd) {
      setIsPlaying(false);
      return;
    }
    const timer = window.setTimeout(() => {
      goTo(caseIndex, stepIndex + 1, true, true);
    }, 700);
    return () => {
      window.clearTimeout(timer);
    };
  }, [isPlaying, hasArrived, isAtEnd, caseIndex, stepIndex]);

  function handleKeyDown(event: React.KeyboardEvent) {
    if (caseIndex < 0) {
      return;
    }
    if (event.key === "ArrowRight" && !isAtEnd) {
      goTo(caseIndex, stepIndex + 1, true, false);
    }
    if (event.key === "ArrowLeft" && stepIndex > 0) {
      goTo(caseIndex, stepIndex - 1, false, false);
    }
  }

  const isDimmed = caseIndex >= 0;

  return (
    <section id="architecture" className="scroll-mt-16 border-t bg-card/40 py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="See it run" title="Follow an issue through Bugbell">
          {diagramCaption}
        </SectionHeading>

        <div className="mt-12 rounded-2xl border bg-card p-4 shadow-[0_24px_60px_-36px_rgba(31,36,48,0.3)] sm:p-6">
          <DiagramViewport>
            <svg viewBox="0 0 960 460" role="img" className="block h-full w-full font-sans">
              <title>How Bugbell helps</title>
              <desc>{diagramDescription}</desc>
              <defs>
                <marker
                  id="architecture-arrow"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path
                    d="M2 1L8 5L2 9"
                    fill="none"
                    stroke="context-stroke"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </marker>
              </defs>

              {containers.map((container) => (
                <g key={container.id}>
                  <rect
                    x={container.x}
                    y={container.y}
                    width={container.width}
                    height={container.height}
                    rx={12}
                    fill="none"
                    stroke="var(--border)"
                    strokeWidth={1.5}
                    strokeDasharray="6 4"
                  />
                  <text
                    x={container.titleX}
                    y={container.titleY}
                    dominantBaseline="central"
                    className="fill-foreground text-[14px] font-semibold"
                  >
                    {container.title}
                  </text>
                </g>
              ))}

              {connections.map((connection) => {
                const isActive = isDimmed && litIds.has(connection.id);
                return (
                  <g
                    key={connection.id}
                    className="transition-opacity duration-300"
                    opacity={isDimmed && !isActive ? 0.2 : 1}
                  >
                    <path
                      ref={(pathElement) => {
                        pathRefs.current[connection.id] = pathElement;
                      }}
                      d={connection.d}
                      fill="none"
                      stroke={isActive ? "var(--bell)" : "var(--muted-foreground)"}
                      strokeWidth={isActive ? 1.75 : 1}
                      strokeDasharray={isActive ? undefined : "3 3"}
                      markerEnd="url(#architecture-arrow)"
                    />
                    {connection.label ? (
                      <text
                        x={connection.label.x}
                        y={connection.label.y}
                        textAnchor={connection.label.anchor as "start" | "middle" | "end"}
                        dominantBaseline="central"
                        className="fill-muted-foreground text-[12px]"
                      >
                        {connection.label.text}
                      </text>
                    ) : null}
                  </g>
                );
              })}

              {tiles.map((tile) => (
                <g
                  key={tile.id}
                  className="transition-opacity duration-300"
                  opacity={isDimmed && !litIds.has(tile.id) ? 0.2 : 1}
                >
                  <rect
                    x={tile.x}
                    y={tile.y}
                    width={tileSize}
                    height={tileSize}
                    rx={10}
                    fill={categoryColors[tile.category]}
                  />
                  <svg
                    x={tile.x + 8}
                    y={tile.y + 8}
                    width={24}
                    height={24}
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="#ffffff"
                    strokeWidth={2}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    dangerouslySetInnerHTML={{ __html: iconPaths[tile.icon] ?? "" }}
                  />
                  <text
                    x={tile.label.x}
                    y={tile.label.y}
                    textAnchor={tile.label.anchor as "start" | "middle" | "end"}
                    dominantBaseline="central"
                    className="fill-muted-foreground text-[12px]"
                  >
                    {tile.label.text}
                  </text>
                </g>
              ))}

              {arrivedTile ? (
                <rect
                  x={arrivedTile.x - 4}
                  y={arrivedTile.y - 4}
                  width={tileSize + 8}
                  height={tileSize + 8}
                  rx={13}
                  fill="none"
                  stroke="var(--bell)"
                  strokeWidth={2}
                />
              ) : null}
              <circle ref={dotRef} r={5} fill="var(--bell)" opacity={isDotVisible ? 1 : 0} />
            </svg>
          </DiagramViewport>

          <div className="mt-4 flex flex-wrap gap-x-5 gap-y-2 text-xs text-muted-foreground">
            {legend.map((legendItem) => (
              <span key={legendItem.category} className="inline-flex items-center gap-1.5">
                <span
                  className="size-3 rounded-[4px]"
                  style={{ backgroundColor: categoryColors[legendItem.category] }}
                />
                {legendItem.text}
              </span>
            ))}
          </div>

          <div className="mt-6 border-t pt-6" onKeyDown={handleKeyDown}>
            <div className="flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
              <div role="tablist" aria-label="Diagram cases" className="flex w-full flex-col gap-1 rounded-xl bg-muted p-1 sm:flex-row lg:w-auto">
                {cases.map((diagramCase, diagramCaseIndex) => {
                  const CaseIcon = caseIcons[diagramCaseIndex] ?? Bell;
                  const isSelected = diagramCaseIndex === caseIndex;
                  return (
                    <button
                      key={diagramCase.id}
                      type="button"
                      role="tab"
                      aria-selected={isSelected}
                      onClick={() => {
                        goTo(diagramCaseIndex, 0, true, true);
                      }}
                      className={cn(
                        "flex flex-1 items-center gap-2 rounded-lg px-3 py-2 text-left text-sm font-medium transition-all lg:flex-none",
                        isSelected
                          ? "bg-card text-foreground shadow-sm ring-1 ring-foreground/5"
                          : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      <CaseIcon className={cn("size-4 shrink-0", isSelected ? "text-bell" : "")} />
                      <span className="min-w-0">{diagramCase.title}</span>
                      <span className="ml-auto shrink-0 rounded-full bg-background/80 px-1.5 text-xs tabular-nums text-muted-foreground lg:ml-1">
                        {diagramCase.steps.length}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center gap-1.5">
                <Button
                  variant="outline"
                  size="icon"
                  aria-label="Previous step"
                  disabled={caseIndex < 0 || stepIndex <= 0}
                  onClick={() => {
                    goTo(caseIndex, stepIndex - 1, false, false);
                  }}
                >
                  <ChevronLeft />
                </Button>
                <Button className="min-w-24 gap-1.5" onClick={togglePlay}>
                  {isPlaying ? <Pause /> : isAtEnd ? <RotateCcw /> : <Play />}
                  {isPlaying ? "Pause" : isAtEnd ? "Replay" : "Play"}
                </Button>
                <Button
                  variant="outline"
                  size="icon"
                  aria-label="Next step"
                  disabled={caseIndex < 0 || isAtEnd}
                  onClick={() => {
                    goTo(caseIndex, stepIndex + 1, true, false);
                  }}
                >
                  <ChevronRight />
                </Button>
                <Button variant="ghost" className="ml-1 text-muted-foreground" disabled={caseIndex < 0} onClick={showAll}>
                  Show all
                </Button>
              </div>
            </div>

            <div className="mt-5 flex items-center gap-3">
              <div className="flex flex-1 gap-1" aria-hidden="true">
                {(steps.length > 0 ? steps : cases[0].steps).map((step, progressIndex) => (
                  <span
                    key={`${step.conn}-${progressIndex}`}
                    className={cn(
                      "h-1.5 flex-1 rounded-full transition-colors duration-300",
                      caseIndex < 0 || progressIndex > stepIndex
                        ? "bg-muted"
                        : progressIndex < stepIndex || hasArrived
                          ? "bg-bell"
                          : "bg-bell/40",
                    )}
                  />
                ))}
              </div>
              <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                {caseIndex < 0 ? "Not started" : `Step ${stepIndex + 1} of ${steps.length}`}
              </span>
            </div>

            <div
              aria-live="polite"
              className="mt-4 flex min-h-16 items-start gap-3 rounded-xl border bg-background/60 p-4 text-sm"
            >
              {currentStep ? (
                <span className="flex size-6 shrink-0 items-center justify-center rounded-full bg-bell text-xs font-semibold text-white tabular-nums">
                  {stepIndex + 1}
                </span>
              ) : (
                <MousePointerClick className="mt-0.5 size-4 shrink-0 text-bell" />
              )}
              <p className={cn("leading-relaxed", currentStep ? "text-foreground" : "text-muted-foreground")}>
                {currentStep ? currentStep.caption : idleCaption}
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

function litElementIds(steps: { conn: string }[], stepIndex: number, hasArrived: boolean): Set<string> {
  const litIds = new Set<string>();
  steps.slice(0, stepIndex + 1).forEach((step, index) => {
    const connection = connections.find((candidate) => candidate.id === step.conn);
    if (!connection) {
      return;
    }
    litIds.add(connection.id);
    litIds.add(connection.from);
    if (index < stepIndex || hasArrived) {
      litIds.add(connection.to);
    }
  });
  return litIds;
}

function tileForConnection(connectionId: string) {
  const connection = connections.find((candidate) => candidate.id === connectionId);
  return tiles.find((tile) => tile.id === connection?.to) ?? null;
}
