// SessionStart hook: puts the brief and the current state back in context.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const docs = join(root, "docs", "interno");
console.log("El único encargo es docs/interno/ENCARGO.md. Releelo si no lo tenés en contexto.");
console.log("Tareas: docs/interno/tareas.json. Decisiones: docs/interno/decisiones.md.\n");
try {
  console.log(readFileSync(join(docs, "ESTADO.md"), "utf8"));
} catch {
  console.log("No hay docs/interno/ESTADO.md: empezá por la ola 0.");
}
