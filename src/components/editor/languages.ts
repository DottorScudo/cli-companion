import type { Extension } from "@codemirror/state";
import type { EditorLanguage } from "../../lib/editorLanguage";

/**
 * La grammatica di CodeMirror per un linguaggio, caricata solo quando serve: ogni pacchetto e' un
 * pezzo a parte del bundle. `text` non ha grammatica.
 */
export async function loadLanguage(id: EditorLanguage): Promise<Extension> {
  switch (id) {
    case "javascript":
      return (await import("@codemirror/lang-javascript")).javascript();
    case "jsx":
      return (await import("@codemirror/lang-javascript")).javascript({ jsx: true });
    case "typescript":
      return (await import("@codemirror/lang-javascript")).javascript({ typescript: true });
    case "tsx":
      return (await import("@codemirror/lang-javascript")).javascript({ jsx: true, typescript: true });
    case "rust":
      return (await import("@codemirror/lang-rust")).rust();
    case "json":
      return (await import("@codemirror/lang-json")).json();
    case "markdown":
      return (await import("@codemirror/lang-markdown")).markdown();
    case "css":
      return (await import("@codemirror/lang-css")).css();
    case "html":
      return (await import("@codemirror/lang-html")).html();
    case "python":
      return (await import("@codemirror/lang-python")).python();
    case "text":
      return [];
  }
}
