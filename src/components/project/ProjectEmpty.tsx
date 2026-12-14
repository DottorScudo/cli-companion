import { Sparkles } from "lucide-react";
import { Button } from "../ui/button";

interface Props {
  onOpenProjectManager: () => void;
}

/** Progetto acceso ma ancora vuoto: spiega come si riempie e apre il Project Manager. */
export default function ProjectEmpty({ onOpenProjectManager }: Props) {
  return (
    <div className="flex h-full items-center justify-center p-6">
      <div className="flex max-w-md flex-col items-center gap-3 text-center">
        <h2 className="text-base font-semibold">Il Progetto è ancora vuoto</h2>
        <p className="text-[13px] leading-relaxed text-text-secondary">
          Il Project Manager costruisce roadmap e backlog parlando con te: raccontagli dove sta andando il progetto e ti
          propone milestone, obiettivi, decisioni e idee. Le proposte compaiono qui, e tu decidi cosa approvare.
        </p>
        <Button
          type="button"
          size="sm"
          onClick={onOpenProjectManager}
          className="h-8 gap-1.5 text-[13px] font-semibold"
        >
          <Sparkles className="!size-3.5" /> Apri il Project Manager
        </Button>
      </div>
    </div>
  );
}
