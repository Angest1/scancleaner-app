import { Card } from "./Card";
import { Skeleton } from "./Feedback";

const KEYS = ["a", "b", "c", "d", "e", "f", "g", "h"];

/** Placeholder with the shape of a grid of cards, so the content lands where it was announced. */
export function SkeletonCards({ count = 4 }: { count?: number }) {
  return (
    <div aria-hidden="true" className="sc-skeleton-in grid grid-cols-1 lg:grid-cols-2 gap-3">
      {KEYS.slice(0, count).map((key) => (
        <Card key={key} className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-3">
            <Skeleton className="h-4 w-2/5" />
            <Skeleton className="h-5 w-20 rounded-full" />
          </div>
          <Skeleton className="h-3 w-full" />
          <Skeleton className="h-3 w-4/5" />
          <Skeleton className="h-7 w-32 rounded-[8px]" />
        </Card>
      ))}
    </div>
  );
}

/** Placeholder with the shape of a list of rows. */
export function SkeletonRows({ count = 6 }: { count?: number }) {
  return (
    <div aria-hidden="true" className="sc-skeleton-in">
      <Card padded={false} className="overflow-hidden divide-y divide-border-subtle">
        {KEYS.slice(0, count).map((key) => (
          <div key={key} className="px-3.5 py-3 flex items-center gap-3">
            <Skeleton className="h-4 w-4" />
            <div className="flex-1 flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-2/5" />
              <Skeleton className="h-3 w-3/5" />
            </div>
            <Skeleton className="h-4 w-16" />
          </div>
        ))}
      </Card>
    </div>
  );
}
