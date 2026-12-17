import { PlanBadge } from "./PlanBadge";
import { ReviewBadge } from "./ReviewBadges";
import { isPlan } from "../../lib/plan";
import { isReview } from "../../lib/review";
import type { Task } from "../../lib/board";

/** Badge del tipo del task: "Revisione" o "Pianificazione"; niente per un task di lavoro. */
export default function KindBadge({ task, className }: { task: Pick<Task, "kind">; className?: string }) {
  if (isReview(task)) return <ReviewBadge className={className} />;
  if (isPlan(task)) return <PlanBadge className={className} />;
  return null;
}
