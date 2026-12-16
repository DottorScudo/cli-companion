import AgentBotsSection from "./bots/AgentBotsSection";
import { SettingsPage } from "./shared";

/** Generale › Bot: i Bot-agente (compito, agente, modello, effort, skill). */
export default function BotsPage() {
  return (
    <SettingsPage
      title="Bot"
      description="Un Bot è un agente con un compito: si avvia dal menu delle sessioni o esegue i task che può fare."
    >
      <AgentBotsSection />
    </SettingsPage>
  );
}
