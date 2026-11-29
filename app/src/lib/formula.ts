// A small arithmetic evaluator for explainer views: numbers, variables, + - * / ^ %, brackets
// and a few functions. No eval, no property access; anything else is an error.
const FUNCTIONS: Record<string, (...a: number[]) => number> = {
  min: Math.min, max: Math.max, sqrt: Math.sqrt, abs: Math.abs, round: Math.round,
  floor: Math.floor, ceil: Math.ceil, log: Math.log, exp: Math.exp, pow: Math.pow,
};

export function evaluate(formula: string, vars: Record<string, number>): number {
  if (formula.length > 300) throw new Error("Formula too long");
  const tokens = formula.match(/\d+(?:\.\d+)?(?:e[+-]?\d+)?|[A-Za-z_]\w*|[-+*/^%(),]|\S/g) ?? [];
  let i = 0;
  const peek = () => tokens[i];
  const take = (t?: string) => {
    if (t !== undefined && tokens[i] !== t) throw new Error(`Expected ${t}`);
    return tokens[i++];
  };
  const expr = (): number => {
    let v = term();
    while (peek() === "+" || peek() === "-") v = take() === "+" ? v + term() : v - term();
    return v;
  };
  const term = (): number => {
    let v = power();
    while (peek() === "*" || peek() === "/" || peek() === "%") {
      const op = take();
      const r = power();
      v = op === "*" ? v * r : op === "/" ? v / r : v % r;
    }
    return v;
  };
  const power = (): number => {
    const b = unary();
    return peek() === "^" ? (take(), Math.pow(b, power())) : b;
  };
  const unary = (): number => (peek() === "-" ? (take(), -unary()) : peek() === "+" ? (take(), unary()) : atom());
  const atom = (): number => {
    const t = take();
    if (t === undefined) throw new Error("Unexpected end");
    if (t === "(") {
      const v = expr();
      take(")");
      return v;
    }
    if (/^\d/.test(t)) return Number(t);
    if (/^[A-Za-z_]/.test(t)) {
      if (peek() === "(") {
        const f = Object.hasOwn(FUNCTIONS, t) ? FUNCTIONS[t] : undefined;
        if (!f) throw new Error(`Unknown function ${t}`);
        take("(");
        const args = [expr()];
        while (peek() === ",") (take(), args.push(expr()));
        take(")");
        return f(...args);
      }
      if (!Object.hasOwn(vars, t)) throw new Error(`Unknown name ${t}`);
      return vars[t] as number;
    }
    throw new Error(`Unexpected ${t}`);
  };
  const v = expr();
  if (i < tokens.length) throw new Error(`Unexpected ${tokens[i]}`);
  return v;
}
