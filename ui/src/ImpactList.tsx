// What a change could affect, as a list, and why. Every repository string is
// rendered as React text.

import { moduleOf } from './model';
import type { Affected, Impact, Neighbor } from './types';

/** The calls that lead from something affected to the change, both included;
 *  empty if it is not affected.
 *  Example: `chainTo(impact, 'go:main/openPlace')` is `openPlace`, `getPlace`, `request`. */
export function chainTo(impact: Impact, id: string): Neighbor[] {
  const by = new Map(impact.affected.map((a) => [a.id, a]));
  const chain: Neighbor[] = [];
  let at = by.get(id);
  let end = id;
  while (at) {
    chain.push(at);
    end = at.via;
    at = by.get(at.via);
  }
  // For a module, the chain ends at the one of its functions that is called.
  return chain.length > 0 ? [...chain, { id: end, name: end.slice(end.indexOf('/') + 1) }] : [];
}

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;
const away = (steps: number) => (steps === 1 ? 'Calls it directly' : `${steps} steps away`);

/** Functions to go to, each with its module. */
function Rows({ of, onSelect }: { of: Neighbor[]; onSelect: (id: string) => void }) {
  return of.map((n) => (
    <li key={n.id}>
      <button type="button" className="button" data-node-id={n.id} title={n.id} onClick={() => onSelect(n.id)}>
        {n.name}
      </button>
      <span className="elsewhere">{moduleOf(n.id).slice(n.id.indexOf(':') + 1)}</span>
    </li>
  ));
}

/** All that is affected, the nearest first. */
function ByDistance({ of, onSelect }: { of: Affected[]; onSelect: (id: string) => void }) {
  const steps = [...new Set(of.map((a) => a.steps))].sort((a, b) => a - b);
  return steps.map((s) => {
    const rows = of.filter((a) => a.steps === s);
    return (
      <section key={s} className={`step step-${Math.min(s, 4)}`}>
        <h3>
          {away(s)} ({rows.length})
        </h3>
        <ul>
          <Rows of={rows} onSelect={onSelect} />
        </ul>
      </section>
    );
  });
}

interface Props {
  impact: Impact;
  selected: string | null;
  onSelect: (id: string) => void;
}

/** What a change could affect; or, for something else that is selected, how
 *  the change could reach it.
 *  Example: `<ImpactList impact={impact} selected="go:main/openPlace" onSelect={select} />`. */
export function ImpactList({ impact, selected, onSelect }: Props) {
  const { node, affected, definitions, modules, truncated } = impact;
  const chain = selected === null ? [] : chainTo(impact, selected);
  const steps = affected.find((a) => a.id === selected)?.steps;
  const inModule = affected.filter((a) => moduleOf(a.id) === selected);
  const body = () => {
    if (selected === null || selected === node.id) {
      if (definitions === 0) return <p>No callers recorded.</p>;
      return (
        <>
          <p>
            {count(definitions, 'function')} in {count(modules, 'module')} could be affected by a change to {node.name}.{truncated && ` The nearest ${affected.length} are listed.`}
          </p>
          <ByDistance of={affected} onSelect={onSelect} />
        </>
      );
    }
    if (steps !== undefined) {
      return (
        <>
          <p>
            Could be affected by a change to {node.name}, {steps === 1 ? 'which it calls' : `${steps} steps away`}:
          </p>
          <ul className="chain">
            <Rows of={chain} onSelect={onSelect} />
          </ul>
        </>
      );
    }
    if (inModule.length > 0) {
      return (
        <>
          <p>
            {count(inModule.length, 'function')} here could be affected by a change to {node.name}.
          </p>
          <ByDistance of={inModule} onSelect={onSelect} />
        </>
      );
    }
    return <p>{moduleOf(selected) === node.id ? `This is part of ${node.name}.` : `No recorded calls lead from here to ${node.name}.`}</p>;
  };
  return (
    <div className="impact" data-testid="impact">
      {body()}
      <p className="muted">Based on the calls Leña recorded: some may be missing, and some may be matched to the wrong function.</p>
    </div>
  );
}
