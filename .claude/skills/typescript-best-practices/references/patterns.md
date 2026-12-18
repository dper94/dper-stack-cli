# Patrones de TypeScript

Ejemplos de código para cada regla de `SKILL.md`. Los principios subyacentes son independientes del lenguaje. Ver las skills de principios **type-system-discipline** y **software-design-principles** (principio 4 sobre validación en fronteras).

## Tipos de marca (branded types)

Marca los primitivos para que no se puedan confundir. Valida una sola vez en la frontera. El código posterior confía en el tipo.

```ts
type AgentId = string & { readonly __brand: "AgentId" };

function isAgentId(input: string): input is AgentId {
  return isUUID(input);
}

function parseAgentId(input: string): AgentId {
  if (!isAgentId(input)) throw new Error(`Invalid agent id: ${input}`);
  return input;
}

function focusAgent(id: AgentId): void {
  /* la entrada es de confianza */
}
```

Respeta la forma `readonly __brand: 'X'`. No inventes una convención nueva.

## Uniones discriminadas

Modela las variantes con un discriminante literal. Todas las variantes comparten el nombre del campo y el valor de cada variante es único, así que las combinaciones imposibles no pueden representarse.

```ts
// No. Un booleano más opcionales permite estados contradictorios.
type DiffState = { loading: boolean; diff?: GitDiff; error?: string };

// Sí. Solo existen estados válidos.
type DiffState =
  | { kind: "loading" }
  | { kind: "ready"; diff: GitDiff }
  | { kind: "error"; error: string };
```

Elige un solo nombre de discriminante (`kind`, `type`, `tag`) y mantenlo.

## Modelado constructivo

Construye el tipo a partir de piezas que son todas legales, en lugar de restringir un tipo laxo con comprobaciones en tiempo de ejecución.

No vacío, mediante una tupla variádica:

```ts
type NonEmpty<T> = [T, ...T[]];

// No: T[] más una comprobación de longitud que cada caller debe repetir
function pickWinner(entries: string[]): string {
  if (entries.length === 0) throw new Error("no entries");
  return entries[Math.floor(Math.random() * entries.length)];
}

// Sí: un valor vacío de este tipo no puede existir
function pickWinner(entries: NonEmpty<string>): string {
  return entries[Math.floor(Math.random() * entries.length)];
}
```

Cuando llegue un `T[]` simple, estréchalo una sola vez con un guard. El hecho viaja entonces en el tipo:

```ts
const isNonEmpty = <T>(arr: T[]): arr is NonEmpty<T> => arr.length > 0;
```

Longitud par, como pares:

```ts
type Pairs<T> = [T, T][];
```

Un rango de tiempo, como inicio más duración:

```ts
// No: un comentario sostiene el invariante
type TimeRange = { start: Date; end: Date }; // start <= end

// Sí: un rango negativo no se puede escribir; deriva end cuando lo necesites
type TimeRange = { start: Date; durationMs: number };
```

Mantén `durationMs` como un número simple. Márcalo con un brand (según Tipos de marca) solo si un número crudo podría pasarse donde se espera una duración, no por reflejo. Elige la representación que hace imposible construir el mal estado y luego expón encima la lectura que necesites (`pairs.flat()`, un helper `rangeEnd()`).

## El tipo total más simple

No refuerces todo. Mantén `T[]` cuando toda operación sobre él sea total:

```ts
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0); // [] da 0, está bien
```

Refuerza cuando el tipo laxo te obliga a mentir en un sitio de uso. Las señales son `!`, `arr[0] as T` y un throw de "esto nunca debería pasar":

```ts
// No: la parcialidad se cuela sin que el compilador lo note
function newestSession(sessions: Session[]): Session {
  return sessions.at(0)!;
}

// Sí: refuerza la entrada; la aserción desaparece
function newestSession(sessions: NonEmpty<Session>): Session {
  return sessions[0];
}
```

Debilitar el resultado a `Session | undefined` es la otra firma total.

## `unknown` en vez de `any`

Los datos externos son siempre `unknown`. Haz narrowing antes de usarlos.

```ts
// No
function handle(input: any) {
  return input.foo.bar;
}

// Sí
function handle(input: unknown) {
  if (typeof input === "object" && input !== null && "foo" in input) {
    // estrechado; el compilador verifica el acceso
  }
}
```

Las fuentes externas incluyen payloads de RPC, `JSON.parse`, `postMessage`, IPC, contenido de archivos, variables de entorno y resultados de base de datos.

## Esquemas antes que guards escritos a mano

Antes de escribir a mano un type guard propiedad por propiedad para datos externos, busca la librería de esquemas en tiempo de ejecución del repositorio y los esquemas existentes. Deja que un solo esquema sea dueño de la validación y deriva de él el tipo de TypeScript. No mantengas a la vez un esquema, una interfaz duplicada y un guard que pueden desincronizarse.

```ts
import { z } from "zod";

const UserSchema = z.object({
  id: z.string().uuid(),
  role: z.enum(["admin", "member"]),
});

type User = z.infer<typeof UserSchema>;

function parseUser(input: unknown): User {
  return UserSchema.parse(input);
}
```

Usa `safeParse` cuando el fallo sea una rama esperada. Usa el helper de inferencia equivalente cuando el repositorio use otra librería de esquemas. No agregues una dependencia de esquemas nueva para un solo guard. Esta regla prefiere el sistema de esquemas en el que el código base ya confía.

## Sin casts con `as`

Cada `as` es un posible crash en tiempo de ejecución. Haz cast solo después de que el sistema de tipos haya verificado la afirmación.

```ts
import { z } from "zod";

// No
const user = data as User;

// No
function isUser(data: unknown): data is User {
  return typeof data === "object" && data !== null && "id" in data;
}

// Sí
const userSchema = z.object({ id: z.string(), name: z.string() });
type User = z.infer<typeof userSchema>;

function parseUser(data: unknown): User {
  return userSchema.parse(data);
}
```

Cuando el tipo va primero, anota el validador con el tipo que demuestra. El compilador rechaza entonces un validador que demuestra menos que el tipo. Quita `name` del objeto de abajo y la asignación deja de compilar.

```ts
type User = { id: string; name: string };

const userSchema: z.ZodType<User> = z.object({
  id: z.string(),
  name: z.string(),
});
```

Al eliminar un `as` de código existente, identifica por qué TypeScript no puede inferir:

- Discriminante ausente: agrégalo y cambia a una unión discriminada.
- Tipo de origen demasiado amplio (p. ej. `Record<string, unknown>`): estréchalo.
- Frontera sin tipar: parsea con el esquema que es dueño de la forma. Agrega un esquema solo donde no exista ninguno.
- Realmente inexpresable: usa un tipo de marca o `satisfies`.

## Jerarquía de narrowing

De mejor a último recurso:

1. **Switch / if sobre una unión discriminada.** El compilador hace el narrowing automáticamente.
2. **Operador `in`.** `"key" in obj` estrecha a las variantes que contienen esa clave.
3. **`typeof` / `instanceof`.** Para primitivos e instancias de clase.
4. **Type guard definido por el usuario.** Cuando lo anterior no alcanza.
5. **Cast con `as`.** Solo después de validar.

```ts
function area(s: Shape): number {
  if ("radius" in s) return Math.PI * s.radius ** 2; // estrechado a círculo
  return s.width * s.height; // estrechado a rectángulo
}
```

## Type guards

Un guard debe verificar de verdad lo que afirma. Un guard que miente es peor que `as`.

```ts
function isCircle(s: Shape): s is Shape & { kind: "circle" } {
  return s.kind === "circle";
}
```

Prefiere el narrowing por discriminante cuando sea posible.

## Exhaustividad

En las ramas `default`, asigna el discriminante a una variable local de tipo `never`.

```ts
// Switch que devuelve un valor
function area(s: Shape): number {
  switch (s.kind) {
    case "circle":
      return Math.PI * s.radius ** 2;
    case "rect":
      return s.width * s.height;
    default: {
      const _exhaustive: never = s;
      return _exhaustive;
    }
  }
}

// Switch void
function handle(s: Shape): void {
  switch (s.kind) {
    case "circle":
      drawCircle(s);
      break;
    case "rect":
      drawRect(s);
      break;
    default: {
      const _exhaustive: never = s;
      void _exhaustive;
    }
  }
}
```

Usa el estilo con `return` en los switch que devuelven un valor y el estilo `void` en los switch de sentencias.

## `satisfies` en vez de `as`

`satisfies` valida sin ensanchar (widening) los tipos literales.

```ts
// No. Ensancha y pierde los tipos literales.
const config = { theme: "dark", cols: 3 } as Config;

// Sí. Valida Y preserva los tipos literales.
const config = { theme: "dark", cols: 3 } satisfies Config;
// config.theme es "dark" (literal), no string
```

## Validación en la frontera

Valida una sola vez donde los datos entran. Confía en los tipos dentro del sistema. Ver la skill **software-design-principles**, principio 4.

- **Formatos de transporte** (proto, JSON-RPC): parsea con `ignoreUnknownFields` para que los cambios compatibles hacia adelante no rompan a los clientes antiguos.
- **JSON persistido:** blob versionado con un try/catch alrededor del parseo.
- **No re-valides** en lo profundo de las cadenas de llamadas.

## Tipos derivados de esquemas

Cuando un `.proto`, una especificación OpenAPI, un esquema GraphQL o una migración de base de datos ya define una forma, deriva de los tipos generados en lugar de duplicarlos.

```ts
// No. Forma duplicada, se desincroniza cuando cambia el esquema.
type CheckSummary = {
  totalCount: number;
  checks: { name: string; status: string }[];
};
function renderChecks(s: CheckSummary) {
  /* ... */
}

// Sí. Deriva del tipo generado a partir del esquema.
import type { ChecksMessage } from "<módulo generado>";
function renderChecks(s: Pick<ChecksMessage, "totalCount" | "checks">) {
  /* ... */
}
```

Usa `Pick`, `Omit`, `Parameters`, `ReturnType`, `Awaited` y `typeof` antes de escribir una interfaz nueva.

## Argumentos como objeto

```ts
// No. Intercambia dos argumentos y sigue compilando.
openFile(uri, {
  startLineNumber: 10,
  startColumn: 1,
  endLineNumber: 10,
  endColumn: 1,
});

// Sí. Independiente del orden, se explica solo.
openFile({
  uri,
  selection: {
    startLineNumber: 10,
    startColumn: 1,
    endLineNumber: 10,
    endColumn: 1,
  },
});
```

Omítelo en rutas calientes: render por frame, tokenizers, parsers y cualquier cosa en un bucle cerrado donde importe el costo de la asignación.
