import { CircleHelp } from "lucide-react";
import { statusLegend } from "../../lib/status";
import StatusDot from "../StatusDot";
import { DropdownMenu, DropdownMenuContent, DropdownMenuLabel, DropdownMenuTrigger } from "../ui/dropdown-menu";
import { ICON_BTN } from "./styles";

const LEGEND = statusLegend();

/**
 * Icona "?" nel piede della sidebar: cosa significano i pallini (al lavoro, aspetta te, ferma, finita,
 * fallita). Ogni stato ha sempre accanto la sua parola, la legenda spiega cosa fare.
 */
export default function StatusLegend() {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          aria-label="Legenda degli stati"
          title="Cosa significano i pallini"
          className={`${ICON_BTN} h-[30px] w-[30px]`}
        >
          <CircleHelp />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent side="top" align="end" className="w-[290px] p-1">
        <DropdownMenuLabel className="text-[11px] font-medium uppercase tracking-[0.07em] text-faint">
          Cosa significano i pallini
        </DropdownMenuLabel>
        <ul className="m-0 flex list-none flex-col p-0">
          {LEGEND.map(({ tone, word, hint }) => (
            <li key={tone} className="flex items-start gap-[11px] px-2.5 py-1.5">
              <StatusDot tone={tone} label={word} className="mt-[5px]" />
              <span className="min-w-0 text-[13px]">
                <b className="block font-medium text-foreground">{word}</b>
                <small className="block text-[11.5px] text-faint">{hint}</small>
              </span>
            </li>
          ))}
        </ul>
        <p className="m-0 border-t px-2.5 pb-1.5 pt-2 text-[11.5px] text-faint">
          Ciò che aspetta te o è fallito si raccoglie in "In attesa di te".
        </p>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
