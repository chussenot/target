import { Badge, Flex, Text } from '@backstage/ui';
import type { Dossier } from '../../../api';
import { declaredOrNot } from '../../../components';
import { UPPER_BOUND } from '../../../wording';
import {
  breakdownRows,
  capped,
  clamped,
  confidenceChecks,
  definitionText,
  evidenceFacts,
  formatNumber,
  operationText,
} from './dossierText';
import {
  Breakdown,
  EntityTable,
  Facts,
  Id,
  NotShown,
  RefList,
  Section,
} from './parts';

/** The most characters of one question or one unknown the panel shows. */
const TEXT_LIMIT = 600;

/** The two directions of a dossier are told apart by their words and by their border. */
const IMPACT_STYLE = {
  borderLeft: '4px solid var(--bui-warning-border, currentColor)',
  paddingLeft: 'var(--bui-space-3)',
};
const EXPOSURE_STYLE = {
  borderLeft: '4px dashed var(--bui-border-2, currentColor)',
  paddingLeft: 'var(--bui-space-3)',
};

/** Who the target is, as the catalog declares it. */
export function TargetFacts(props: { dossier: Dossier }) {
  const { target } = props.dossier;
  return (
    <Facts
      facts={[
        { name: 'Entity', value: target.ref },
        { name: 'Kind', value: target.kind },
        { name: 'Declared type', value: declaredOrNot(target.type) },
        { name: 'Declared owner', value: declaredOrNot(target.owner) },
        { name: 'Declared system', value: declaredOrNot(target.system) },
        {
          name: 'Domain declared by the system',
          value: declaredOrNot(target.domain),
        },
        { name: 'Declared lifecycle', value: declaredOrNot(target.lifecycle) },
        ...(target.platform
          ? [{ name: 'Platform entity', value: 'marked in the configuration' }]
          : []),
      ]}
    />
  );
}

/** The labels of the target, each with its rule and the evidence the API gives for it. */
export function WhySection(props: { dossier: Dossier }) {
  const { why } = props.dossier;
  return (
    <Section id="dossier-why" title="Labels and their evidence">
      {why.length === 0 && (
        <Text as="p" variant="body-small">
          The target carries no label under the thresholds of this analysis.
        </Text>
      )}
      {why.map(({ label, supporting }) => (
        <Flex
          key={label.id}
          direction="column"
          gap="1"
          data-testid={`target-dossier-label-${label.id}`}
        >
          <div>
            <Badge size="small">{label.displayText}</Badge>
          </div>
          <Text as="p" variant="body-small">
            {label.rule}
          </Text>
          <Facts
            facts={[
              ...evidenceFacts(label.evidence),
              ...(supporting.nodes.count > 0
                ? [
                    {
                      name: 'Supporting entities',
                      value: String(supporting.nodes.count),
                    },
                  ]
                : []),
            ]}
          />
        </Flex>
      ))}
    </Section>
  );
}

/** What requires the target: the blast radius, with its words, and its breakdowns. */
export function ImpactSection(props: { dossier: Dossier }) {
  const { impact } = props.dossier;
  return (
    <Section
      id="dossier-impact"
      title="Impact: what requires this target"
      caption={`Dependent → target. Every declared dependency is read as required, so each count is an ${impact.qualifier}: what nobody declared is not in it.`}
      style={IMPACT_STYLE}
    >
      <Text as="p" variant="body-medium" data-testid="target-dossier-blast-radius">
        <strong>Blast radius: {impact.transitive.count}</strong>{' '}
        <Text as="span" variant="body-small" color="secondary">
          {UPPER_BOUND}
        </Text>
      </Text>
      <RefList
        label="Direct dependents"
        ids={impact.direct.ids}
        count={impact.direct.count}
      />
      {impact.viaExcludedType.count > 0 && (
        <RefList
          label="Dependents reached through an excluded type"
          ids={impact.viaExcludedType.ids}
          count={impact.viaExcludedType.count}
        />
      )}
      <EntityTable
        label="Transitive dependents"
        entities={impact.transitive.entities}
        count={impact.transitive.count}
      />
      <Breakdown label="Kind" of="Dependents" rows={breakdownRows(impact.byKind)} />
      <Breakdown
        label="Declared system"
        of="Dependents"
        rows={breakdownRows(impact.bySystem, impact.undeclaredSystem)}
      />
      <Breakdown
        label="Declared domain"
        of="Dependents"
        rows={breakdownRows(impact.byDomain)}
      />
      <Breakdown
        label="Declared owner"
        of="Dependents"
        rows={breakdownRows(impact.byOwner, impact.undeclaredOwner)}
      />
      {impact.throughExcludedType.count > 0 && (
        <RefList
          label="Excluded-type nodes the chains go through"
          ids={impact.throughExcludedType.ids}
          count={impact.throughExcludedType.count}
        />
      )}
      {impact.throughMultiProviderApi.length > 0 && (
        <RefList
          label="Multi-provider APIs inside the blast radius, each provider read as required"
          ids={impact.throughMultiProviderApi.map(api => api.api)}
        />
      )}
    </Section>
  );
}

/** What the target itself requires. */
export function ExposureSection(props: { dossier: Dossier }) {
  const { exposure } = props.dossier;
  return (
    <Section
      id="dossier-exposure"
      title="Exposure: what this target requires"
      caption="Target → dependency. What the target requires, directly and through chains of declared dependencies."
      style={EXPOSURE_STYLE}
    >
      <RefList
        label="Direct dependencies"
        ids={exposure.direct.ids}
        count={exposure.direct.count}
      />
      {exposure.viaExcludedType.count > 0 && (
        <RefList
          label="Dependencies reached through an excluded type"
          ids={exposure.viaExcludedType.ids}
          count={exposure.viaExcludedType.count}
        />
      )}
      <EntityTable
        label="Transitive dependencies"
        entities={exposure.transitive.entities}
        count={exposure.transitive.count}
      />
      <RefList
        label="Shared resources among them"
        ids={exposure.sharedResources.ids}
        count={exposure.sharedResources.count}
      />
    </Section>
  );
}

/** The APIs with their operations and consumers, the resources, and the edges of the target. */
export function SurfacesSection(props: { dossier: Dossier }) {
  const { apis, resources, edges } = props.dossier.surfaces;
  return (
    <Section id="dossier-surfaces" title="Surfaces to probe">
      {apis.length === 0 && resources.length === 0 && (
        <Text as="p" variant="body-small">
          No API and no resource is declared around this target.
        </Text>
      )}
      {apis.map(api => {
        const operations = capped(
          api.operations.operations,
          api.operations.count,
        );
        return (
          <Flex
            key={api.api}
            direction="column"
            gap="1"
            data-testid="target-dossier-api"
          >
            <Text as="h4" variant="body-medium" weight="bold">
              API <Id>{api.api}</Id>
              {api.isTarget && ' (the target)'}
            </Text>
            <Text as="p" variant="body-small">
              Declared type {declaredOrNot(api.type)};{' '}
              {definitionText(api.definition)}. An operation has the position
              of its API: operations are listed, not ranked.
            </Text>
            <Text as="p" variant="body-small">
              <strong>Operations: {api.operations.count}</strong>
              {api.operations.count === 0 && ' (none read from the definition)'}
            </Text>
            {operations.shown.length > 0 && (
              <ul
                aria-label={`Operations of ${api.api}`}
                style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
              >
                {operations.shown.map(operationText).map(operation => (
                  <li key={operation}>
                    <code>{operation}</code>
                  </li>
                ))}
              </ul>
            )}
            <NotShown hidden={operations.hidden} />
            <RefList
              label="Declared providers"
              ids={api.providers.ids}
              count={api.providers.count}
            />
            <EntityTable
              label="Declared consumers"
              entities={api.consumers.entities}
              count={api.consumers.count}
            />
          </Flex>
        );
      })}
      {resources.map(resource => (
        <Flex
          key={resource.resource}
          direction="column"
          gap="1"
          data-testid="target-dossier-resource"
        >
          <Text as="h4" variant="body-medium" weight="bold">
            Resource <Id>{resource.resource}</Id>
            {resource.isTarget && ' (the target)'}
          </Text>
          <Text as="p" variant="body-small">
            Declared type {declaredOrNot(resource.type)};{' '}
            {resource.shared
              ? 'shared: its direct dependents span several declared systems or owners.'
              : 'not shared by several declared systems or owners.'}
          </Text>
          <EntityTable
            label="Required by"
            entities={resource.requiredBy.entities}
            count={resource.requiredBy.count}
          />
        </Flex>
      ))}
      <Text as="h4" variant="body-medium" weight="bold">
        Declared dependency edges of the target: {edges.total}
      </Text>
      {edges.listed.length > 0 && (
        <ul
          aria-label="Declared dependency edges of the target"
          style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
        >
          {edges.listed.map(edge => (
            <li
              key={`${edge.source} ${edge.target}`}
              style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}
            >
              <Id>{edge.source}</Id> requires <Id>{edge.target}</Id> (
              {edge.classes.join(', ')}; edge betweenness{' '}
              {formatNumber(edge.betweenness.value)})
              {edge.labels.map(label => (
                <span key={label.id}>
                  {' '}
                  <Badge size="small">{label.displayText}</Badge>
                </span>
              ))}
              {edge.excludedTypeEnd &&
                ' The other end has an excluded type: no rank and no label.'}
            </li>
          ))}
        </ul>
      )}
      <NotShown hidden={edges.total - edges.listed.length} />
    </Section>
  );
}

/** The investigation questions of the API, as it words them. */
export function QuestionsSection(props: { dossier: Dossier }) {
  const { shown, hidden } = capped(props.dossier.questions);
  return (
    <Section id="dossier-questions" title="Investigation questions">
      {shown.length === 0 ? (
        <Text as="p" variant="body-small">
          The dossier raises no question for this target.
        </Text>
      ) : (
        <ol style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}>
          {shown.map(question => (
            <li
              key={`${question.template} ${question.text}`}
              style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}
            >
              {clamped(question.text, TEXT_LIMIT)}
            </li>
          ))}
        </ol>
      )}
      <NotShown hidden={hidden} />
    </Section>
  );
}

/** What the catalog cannot say about the target. */
export function UnknownsSection(props: { dossier: Dossier }) {
  const { shown, hidden } = capped(props.dossier.unknowns);
  return (
    <Section
      id="dossier-unknowns"
      title="Unknowns"
      caption="What the catalog does not declare, in the words of the dossier."
    >
      <ul style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}>
        {shown.map(unknown => (
          <li
            key={`${unknown.id} ${unknown.text}`}
            style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}
          >
            {clamped(unknown.text, TEXT_LIMIT)}
          </li>
        ))}
      </ul>
      <NotShown hidden={hidden} />
    </Section>
  );
}

/** The confidence level and the four checks behind it, each passed or failed in words. */
export function ConfidenceSection(props: { dossier: Dossier }) {
  const { confidence } = props.dossier;
  return (
    <Section id="dossier-confidence" title="Confidence">
      <Text as="p" variant="body-medium" data-testid="target-dossier-confidence-level">
        <strong>Confidence: {confidence.level}</strong> ({confidence.failedChecks}{' '}
        of 4 checks failed)
      </Text>
      <Text as="p" variant="body-small">
        {confidence.meaning}
      </Text>
      <Facts
        facts={confidenceChecks(confidence).map(check => ({
          name: check.name,
          value: `${check.passed ? 'passed' : 'failed'}: ${check.detail}`,
        }))}
      />
    </Section>
  );
}
