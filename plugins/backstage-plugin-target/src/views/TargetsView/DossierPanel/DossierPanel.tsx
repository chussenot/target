import { useApi, useRouteRef } from '@backstage/frontend-plugin-api';
import { Button, Flex, Link, Text } from '@backstage/ui';
import { useEffect, useRef } from 'react';
import { targetApiRef, type Dossier } from '../../../api';
import { displayName, LoadingState, ProblemState } from '../../../components';
import {
  catalogEntityRouteRef,
  catalogGraphLocation,
  catalogGraphRouteRef,
  entityRouteParams,
  explorerLocation,
  explorerRouteRef,
} from '../../../routes';
import { ExperimentsSection } from '../Experiments';
import { WhatIfSection } from '../WhatIf';
import {
  ConfidenceSection,
  ExposureSection,
  ImpactSection,
  QuestionsSection,
  SurfacesSection,
  TargetFacts,
  UnknownsSection,
  WhySection,
} from './sections';
import { useDossier, type MarkdownState } from './useDossier';

/**
 * The dossier of the target selected in the Targets view, as the API returns it, on the
 * snapshot of the view: who the target is, its labels with their evidence, what requires it
 * and what it requires, its surfaces, the questions, the unknowns and the confidence, then
 * the what-if, then the experiments. It lays out what the API computed and computes nothing of the graph.
 */
export function DossierPanel(props: {
  entityRef: string;
  /** The snapshot the view is pinned to: every request of the panel names it. */
  snapshot: string;
  onClose: () => void;
  /** The service no longer holds the snapshot: start the view again on the current one. */
  onStale: () => void;
}) {
  const { entityRef, snapshot, onClose, onStale } = props;
  const api = useApi(targetApiRef);
  const { dossier, markdown, showMarkdown, hideMarkdown } = useDossier(
    api,
    entityRef,
    snapshot,
  );
  const heading = useRef<HTMLHeadingElement>(null);
  // Selecting a target moves the reader to its dossier, with the keyboard too.
  useEffect(() => {
    heading.current?.focus();
  }, [entityRef]);

  const name =
    dossier.status === 'ready' ? displayName(dossier.value.target) : entityRef;

  return (
    <section
      aria-labelledby="target-dossier-heading"
      data-testid="target-dossier-panel"
      style={{
        border: '1px solid var(--bui-border-1, currentColor)',
        borderRadius: 'var(--bui-radius-3, 8px)',
        padding: 'var(--bui-space-4)',
      }}
    >
      <Flex direction="column" gap="4">
        <Flex justify="between" align="start" gap="4">
          <Text
            as="h2"
            variant="title-small"
            id="target-dossier-heading"
            ref={heading}
            tabIndex={-1}
          >
            Dossier of {name}
          </Text>
          <Button variant="secondary" size="small" onPress={onClose}>
            Close the dossier
          </Button>
        </Flex>
        {dossier.status === 'loading' && <LoadingState what="the dossier" />}
        {dossier.status === 'failed' && (
          <ProblemState
            error={dossier.error}
            onRetry={dossier.retry}
            onReload={onStale}
          />
        )}
        {dossier.status === 'ready' && (
          <>
            <Text as="p" variant="body-small" color="secondary">
              Read from snapshot{' '}
              <code
                data-testid="target-dossier-snapshot"
                style={{ overflowWrap: 'anywhere' }}
              >
                {dossier.value.snapshot.id}
              </code>
              , the one of the table. Everything below is computed from the
              dependencies the catalog declared.
            </Text>
            <TargetFacts dossier={dossier.value} />
            <DossierLinks dossier={dossier.value} />
            <MarkdownForm
              markdown={markdown}
              onShow={showMarkdown}
              onHide={hideMarkdown}
              onStale={onStale}
            />
            <WhySection dossier={dossier.value} />
            <ImpactSection dossier={dossier.value} />
            <ExposureSection dossier={dossier.value} />
            <SurfacesSection dossier={dossier.value} />
            <QuestionsSection dossier={dossier.value} />
            <UnknownsSection dossier={dossier.value} />
            <ConfidenceSection dossier={dossier.value} />
            <WhatIfSection
              target={dossier.value.target.ref}
              snapshot={dossier.value.snapshot.id}
              onStale={onStale}
            />
            <ExperimentsSection
              target={dossier.value.target.ref}
              labels={dossier.value.why.map(({ label }) => label)}
              snapshot={dossier.value.snapshot.id}
              onStale={onStale}
            />
          </>
        )}
      </Flex>
    </section>
  );
}

/**
 * Where to go from a dossier: the Topology Explorer centred on the target, on the same
 * snapshot; the Catalog Graph page rooted at it, for every relation the catalog holds; and
 * its page in the catalog. Each address is built from a route of the application and from
 * the entity ref as a parameter, never from a text of the API read as an address.
 */
function DossierLinks(props: { dossier: Dossier }) {
  const { target, snapshot } = props.dossier;
  const explorerPath = useRouteRef(explorerRouteRef);
  const catalogGraphPath = useRouteRef(catalogGraphRouteRef);
  const catalogEntityPath = useRouteRef(catalogEntityRouteRef);
  const entity = entityRouteParams(target.ref);

  return (
    <Flex gap="4" style={{ flexWrap: 'wrap' }} data-testid="target-dossier-links">
      {explorerPath && (
        <Link href={explorerLocation(explorerPath(), target.ref, snapshot.id)}>
          Open in the Topology Explorer
        </Link>
      )}
      {catalogGraphPath ? (
        <Link href={catalogGraphLocation(catalogGraphPath(), target.ref)}>
          Catalog Graph rooted at this entity
        </Link>
      ) : (
        <Text variant="body-small" color="secondary">
          Catalog Graph is not installed in this application: no link to it.
        </Text>
      )}
      {catalogEntityPath && entity && (
        <Link href={catalogEntityPath(entity)}>Catalog entity page</Link>
      )}
    </Flex>
  );
}

/**
 * The Markdown form of the dossier, read from the API when asked for and shown as its
 * source, in a `pre`: its links and its markup are characters, and nothing in it can be
 * followed or run.
 */
function MarkdownForm(props: {
  markdown: MarkdownState;
  onShow: () => void;
  onHide: () => void;
  onStale: () => void;
}) {
  const { markdown, onShow, onHide, onStale } = props;
  return (
    <Flex direction="column" gap="2" data-testid="target-dossier-markdown">
      <div>
        {markdown.status === 'hidden' ? (
          <Button variant="secondary" size="small" onPress={onShow}>
            Show the Markdown form
          </Button>
        ) : (
          <Button variant="secondary" size="small" onPress={onHide}>
            Hide the Markdown form
          </Button>
        )}
      </div>
      {markdown.status === 'loading' && (
        <LoadingState what="the Markdown form of the dossier" />
      )}
      {markdown.status === 'failed' && (
        <ProblemState error={markdown.error} onRetry={onShow} onReload={onStale} />
      )}
      {markdown.status === 'ready' && (
        <pre
          aria-label="The dossier as Markdown source"
          // Shown whole, wrapped: no box of its own to scroll, so nothing to reach but the page.
          style={{
            margin: 0,
            padding: 'var(--bui-space-3)',
            whiteSpace: 'pre-wrap',
            overflowWrap: 'anywhere',
            border: '1px solid var(--bui-border-1, currentColor)',
            fontFamily: 'var(--bui-font-monospace, monospace)',
            fontSize: 'var(--bui-font-size-2, 0.875rem)',
          }}
        >
          {markdown.text}
        </pre>
      )}
    </Flex>
  );
}
