import { cn } from "@/lib/utils";

interface LoadingSkeletonProps {
  rows?: number;
  className?: string;
}

export function LoadingSkeleton({ rows = 3, className }: LoadingSkeletonProps) {
  return (
    <div
      role="status"
      aria-label="Loading content"
      className={cn("space-y-3 rounded-md border border-border bg-card p-5", className)}
    >
      {Array.from({ length: rows }).map((_, index) => (
        <div
          key={index}
          className="h-4 rounded bg-muted motion-safe:animate-pulse"
          style={{ width: `${85 - index * 12}%` }}
        />
      ))}
      <span className="sr-only">Loading...</span>
    </div>
  );
}
