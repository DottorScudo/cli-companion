import { memo } from "react";
import type { ReactNode } from "react";
import { House, Inbox } from "lucide-react";
import { goHome, goInbox } from "../../app/actions/view";
import { useInboxCounts } from "../../hooks/useInbox";
import { useShownView } from "../../hooks/useView";
import { cn } from "../../lib/utils";
import WaitCount from "./WaitCount";
import { SELECTED } from "./styles";

function NavItem({ on, onClick, children }: { on: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={on ? "page" : undefined}
      className={cn(
        "relative flex h-[30px] w-full items-center gap-2.5 rounded-md px-2.5 text-left text-[13px] transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring [&_svg]:size-4",
        on ? SELECTED : "text-text-secondary hover:bg-surface hover:text-foreground",
      )}
    >
      {children}
    </button>
  );
}

/** Cima della sidebar: Home e "In attesa di te" con il contatore ambra di tutti i workspace. */
function SidebarNav() {
  const view = useShownView();
  const { total } = useInboxCounts();
  return (
    <nav aria-label="Navigazione" className="flex flex-col gap-px px-2 pb-1 pt-2.5">
      <NavItem on={view === "home"} onClick={goHome}>
        <House aria-hidden="true" />
        Home
      </NavItem>
      <NavItem on={view === "inbox"} onClick={() => goInbox(null)}>
        <Inbox aria-hidden="true" />
        In attesa di te
        <WaitCount count={total} className="ml-auto" />
      </NavItem>
    </nav>
  );
}

export default memo(SidebarNav);
