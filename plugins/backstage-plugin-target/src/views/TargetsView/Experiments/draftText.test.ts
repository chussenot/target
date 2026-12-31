import hubName from '../../../__testUtils__/recorded/workload-hints/proposal-hub-name.json';
import hubSelector from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import type { Draft, Proposal } from '../../../api';
import {
  exportBlockers,
  factName,
  factValue,
  faultText,
  labelText,
  probeText,
  suggestions,
} from './draftText';

const proposal = (hubSelector as { data: Draft }).data.proposal;
const inferred = (hubName as { data: Draft }).data.proposal;

describe('the words of a draft', () => {
  it('names each fact and reads its value from the field the entry names', () => {
    const complete: Proposal = {
      ...proposal,
      workload: {
        environment: 'kind-test',
        namespace: 'shop',
        kind: 'deployment',
        selector: 'app=hub-selector',
        serviceAccount: 'litmus-runner',
      },
      validation: {
        ...proposal.validation,
        probes: [{ ...proposal.validation.probes[0], url: 'http://hub/health' }],
      },
    };
    expect(
      complete.resolution.map(({ field }) => [
        factName(complete, field),
        factValue(complete, field),
      ]),
    ).toEqual([
      ['Environment', 'kind-test'],
      ['Namespace', 'shop'],
      ['Kind of the workload', 'deployment'],
      ['Pod selector', 'app=hub-selector'],
      ['Service account', 'litmus-runner'],
      ['URL of the probe hub-selector', 'http://hub/health'],
    ]);
  });

  it('shows a field it does not know under its path, with no value', () => {
    for (const field of ['workload.cluster', 'validation.probes[7].url', 'workload.toString']) {
      expect(factName(proposal, field)).toBe(field);
      expect(factValue(proposal, field)).toBeUndefined();
    }
  });

  it('takes for a value nothing that is a suggestion', () => {
    expect(factValue(inferred, 'workload.selector')).toBeUndefined();
    expect(suggestions(inferred).map(({ field, suggestion }) => [field, suggestion])).toEqual([
      ['workload.selector', 'backstage.io/kubernetes-id=hub-name'],
    ]);
    expect(suggestions(proposal)).toEqual([]);
  });

  it('counts what is inferred and what is missing as blocking an export', () => {
    expect(exportBlockers(proposal).map(({ field, source }) => [field, source])).toEqual([
      ['workload.environment', 'missing'],
      ['workload.kind', 'missing'],
      ['workload.serviceAccount', 'missing'],
      ['validation.probes[0].url', 'missing'],
    ]);
    expect(
      exportBlockers(inferred).find(({ field }) => field === 'workload.selector')?.source,
    ).toBe('inferred');
  });

  it('writes a fault and a probe with their units', () => {
    expect(faultText(proposal.fault)).toBe(
      'pod-delete: one pod at each round, for 30 seconds, a round every 10 seconds',
    );
    expect(faultText({ ...proposal.fault, scope: { kind: 'percent', percent: 50 } })).toBe(
      'pod-delete: 50 percent of the selected pods at each round, for 30 seconds, a round every 10 seconds',
    );
    expect(probeText(proposal.validation.probes[0])).toBe(
      'GET, expecting status 200, every 2 seconds, each request at most 2 seconds, 1 attempt',
    );
    expect(probeText({ ...proposal.validation.probes[0], attempts: 3 })).toContain(', 3 attempts');
  });

  it('names a label as the dossier does, and by its id when the dossier has none', () => {
    const labels = [{ id: 'fan-in-hub' as const, displayText: 'Fan-in hub' }];
    expect(labelText('fan-in-hub', labels)).toBe('Fan-in hub');
    expect(labelText('transit-point', labels)).toBe('transit-point');
  });
});
