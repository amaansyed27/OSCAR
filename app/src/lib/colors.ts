// Each provider keeps one colour everywhere: given out in the order it was first used, so
// the first provider that ever answered is always --p1. Never-used providers follow.
import { app } from "./state.svelte";

const COUNT = 6;
export function providerOrder(): string[] {
  const used = app.pool?.breakdown?.order ?? [];
  const rest = app.providers.filter((p) => p.credentials.length && !used.includes(p.id)).map((p) => p.id);
  return [...used, ...rest];
}
export function colorOf(provider: string): string {
  const i = providerOrder().indexOf(provider);
  return `var(--p${(i < 0 ? COUNT - 1 : i % COUNT) + 1})`;
}
export function nameOf(provider: string): string {
  return app.providers.find((p) => p.id === provider)?.name.replace(/ (Search|AI|Cloud)$/, "") ?? provider;
}
