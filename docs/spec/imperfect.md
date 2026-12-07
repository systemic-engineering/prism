# Imperfect: a portable spec

*prism-001, 2026-10-27; losses updated to terni 0.8.0 on 2026-12-01; arms renamed `True` / `Maybe` / `False` (wire `"true"` / `"maybe"` / `"false"`) in terni 0.9.0 on 2026-12-07 (prism-034). Written from terni 0.7.0 (`imperfect/src/lib.rs`), so that a port in another language (first: Gleam, for bullet-up) can be checked against the real crate. Test vectors: `imperfect-vectors.json`, generated from the crate by `prismqueer/tests/spec_vectors.rs`.*

## What it is

A result with three cases instead of two:

| Case | Means | Carries |
|---|---|---|
| `True(value)` | It worked, nothing was lost. | the value |
| `Maybe(value, loss)` | Here is what I have. Something was lost on the way, or something isn't settled yet. | the value and the loss |
| `False(error, loss)` | It didn't work. Here is what it cost to get here. | the error and the loss so far |

`Maybe` is the honest middle: "I don't know the rest yet." It promises nothing about the future.

Wire format (terni's serde, used by the vectors):

```json
{"status": "true", "value": 2}
{"status": "maybe", "value": 2, "loss": 1}
{"status": "false", "error": "boom", "loss": 1}
```

## Loss

A loss type has four things: `zero` (nothing lost), `total` (everything lost), `is_zero`, and `combine` (put two losses together, in order).

Laws:

1. **Identity.** `combine(zero, x) = x = combine(x, zero)`.
2. **Associativity.** `combine(combine(a, b), c) = combine(a, combine(b, c))`.
3. **Absorbing total.** `combine(total, x) = total = combine(x, total)`.

The vectors use two loss types:

- **readings** (terni's `Readings<u64, String>`): integers, each under the ruler it was taken in (standing-002: no number without its ruler). Wire: `{"readings": [[value, ruler], …], "all": bool}`. zero = `{readings: [], all: false}`, combine = append the readings (a union: two readings stay two, never added, not even under one ruler), total = `{readings: [], all: true}`, absorbing. All three laws hold. A sum under one ruler is a separate, derived read, not `combine`.
- **located** (terni's `Located<Vec<String>>`): strings saying *what* was lost. Wire: `{"items": [string, …], "all": bool}`. zero = `{items: [], all: false}`, combine = append the items, total = `{items: [], all: true}`, absorbing. All three laws hold.

In both, `total` is a flag beside the collection, never a special collection or a number: it is how a port says "everything is gone". terni 0.7's `count` (saturating add) and `list` (whose `total` was `[]`, the same as `zero`) are gone; prism audits the laws in `prismqueer/tests/loss_laws.rs`.

**Don't use floating-point numbers for a loss you need to compare exactly.** Float addition isn't associative at rounding (measured on `ScalarLoss`, retired with standing-002 P4: prism's numeric losses are `Readings` under a named ruler, whose `combine` never adds; see `laws.md`, "Losses carry their ruler").

## Operations

Rules, case by case. `f`, `g` are the caller's functions.

| Operation | True(v) | Maybe(v, l) | False(e, l) |
|---|---|---|---|
| `map(f)` | True(f(v)) | Maybe(f(v), l) | False(e, l) |
| `map_err(f)` | True(v) | Maybe(v, l) | False(f(e), l) |
| `eh(f)` (bind; aliases `imp`, `tri`) | f(v) | see below | False(e, l), f not called |
| `recover(f)` | True(v) | Maybe(v, l) | see below |
| `unwrap_or(d)` | True(v) | Maybe(v, l) | Maybe(d, l) |
| `loss()` | zero | l | l |
| `compose(next)` (older name for sequencing) | next | see below | False(e, l) |

**`eh(f)` on `Maybe(v, l)`:** run `f(v)` and carry `l` into its result:

- f gives `True(u)` → `Maybe(u, l)`
- f gives `Maybe(u, l2)` → `Maybe(u, combine(l, l2))`
- f gives `False(e2, l2)` → `False(e2, combine(l, l2))`

`compose(next)` on `Maybe(_, l)` follows the same three rules with `next` in place of `f(v)`.

**`recover(f)` on `False(e, l)`:** run `f(e)` and carry `l`:

- f gives `True(u)` → `Maybe(u, l)`. Recovering never makes a `True`: the failure happened.
- f gives `Maybe(u, l2)` → `Maybe(u, combine(l, l2))`
- f gives `False(e2, l2)` → `False(e2, combine(l, l2))`

**Constructors:** `success(v)`, `partial(v, l)`, `failure(e)` = `False(e, zero)`, `failure_with_loss(e, l)`.

**The sequencing context (`Eh`)** lets a caller run several steps and collect their loss:

- each step gives back its value (or its error), and its loss is added to the context, **including a zero loss from a `Maybe`**;
- a `False` step's loss is added too, before its error is returned;
- `finish(v)` gives `True(v)` if **no** step recorded anything, and `Maybe(v, accumulated)` otherwise, even if the accumulated loss is zero.

## Precedence (`join_with`)

Collecting several results is not binding them. `join_with(order, parts)` reads every part and never short-circuits. Under any order, its combined loss is `combine` of every part's loss, in part order.

The order is a caller-supplied `Precedence` with two hooks:
- `known_twist(loss)` marks a `Maybe` whose loss carries a known twist;
- `outranks(error)` answers `Twist` or `Darkness`.

The result:
- **No `False`:** `True(values)`, or `Maybe(values, loss)` if any part is `Maybe`.
- **A `False` but no known twist:** `False(first error, loss)`.
- **A `False` and a known twist:** the first `False` the order ranks `Darkness`; if there is none, `Maybe(values, loss)`.

`values` are the values of the `True` and `Maybe` parts, in order. Payloads that aren't visible are dropped; their loss is not.

There is **no default order**. terni ships none, and a port must make a join without an order impossible to write, not merely discouraged. mirror's `main` signs "a known twist outranks received darkness" (Alex, 2026-11-01). That is a law in the scope whose gate accepts the seal, not in terni.

Laws:
- the loss is independent of the order;
- `True` only if every part is `True`;
- a join of one part is that part;
- splitting a join keeps its loss.

`Measurement::accumulate` follows the same rule for two measurements that both happened: a `False` on either side keeps the first error, and the loss is the combination of both (imperfect `0caa62f`).

## Laws a port must keep

1. **Map is a functor.** `map(id) = id`; `map(f).map(g) = map(g ∘ f)`.
2. **Bind is a monad, given an associative loss.**
   - left identity: `True(a).eh(f) = f(a)`
   - right identity: `m.eh(True) = m`
   - associativity: `m.eh(f).eh(g) = m.eh(x ↦ f(x).eh(g))`. This holds exactly when `combine` is associative, so it fails for float losses.
3. **False short-circuits and keeps its cost.** After a `False`, `eh`, `map` and `compose` don't run anything new, and the loss stays.
4. **Recovery never yields `True`.** `recover` and `unwrap_or` on a `False` give `Maybe` (or another `False`).
5. **`Maybe` is sticky.** No composition turns a `Maybe` back into `True`, not even with zero loss. Only building a fresh `True` does.

## What `Maybe` with zero loss means

"Here is the value, nothing has been lost so far, and it isn't settled." It's a real state, not a rounding of `True`: loss looks back (what was lost), `Maybe` also looks forward (what's still open). That's why it's sticky (law 5) and why the `Eh` context reports it as `Maybe`. In the vectors: every case whose input is `{"status": "maybe", "loss": 0}` or `[]`.

## What must never happen

- **Composition dropping loss.** `map`, `map_err`, `eh`, `recover`, `unwrap_or`, `compose` and the `Eh` context all keep it.
- **A `False` becoming a `True`.**
- **A `Maybe` becoming a `True` through binding.**
- **A failure's earlier cost being thrown away.** `False` carries the loss accumulated before it.
- **Silent loss.** Loss may only leave through exits that say so by name: `ok()` (the value, or nothing), `err()`, `unwrap`/`expect` (value or crash), and conversion to a two-case result (`Result`, which keeps the value of `True` and `Maybe` and drops the loss). A port should give these exits names that make the drop visible.

## Conversions

| From | Gives |
|---|---|
| `Ok(v)` | `True(v)` |
| `Err(e)` | `False(e, zero)` |
| `Some(v)` | `True(v)` |
| `None` | `False((), zero)`: absence is a failure with no further detail |
| `Imperfect` → `Result` | `True(v)` and `Maybe(v, _)` → `Ok(v)`; `False(e, _)` → `Err(e)`. Drops loss: an exit. |

## Checking a port

Run every case in `imperfect-vectors.json`. Each case has `loss` (`readings` or `located`), `op`, `input`, `args` and `expected`, all in the wire format above. Values are integers, errors are strings. The functions the operations use are listed in the file's `functions` field (e.g. `map` adds 1, `eh` returns `args.next` with its value increased by the input value). A mismatch is a bug on one side. If you think it's prism's, write it up as a handoff.

The vectors are regenerated from the crate with `PRISM_SPEC_UPDATE=1 cargo test -p prismqueer --test spec_vectors`, and that test fails if the committed file and the crate ever disagree.
