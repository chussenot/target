import { renderInTestApp } from '@backstage/frontend-test-utils';
import { screen } from '@testing-library/react';
import passThrough from '../__testUtils__/recorded/library-pass-through/targets.json';
import { SnapshotBanner } from './SnapshotBanner';

describe('SnapshotBanner', () => {
  // Spec topology-visualization, "Wording rules visible in the interface".
  it('Exclusions stated', async () => {
    await renderInTestApp(<SnapshotBanner provenance={passThrough} />);

    const banner = screen.getByTestId('target-snapshot');
    expect(banner).toHaveTextContent(passThrough.snapshot.id);
    expect(banner).toHaveTextContent(
      `ingested ${passThrough.snapshot.firstIngestedAt}`,
    );
    expect(banner).toHaveTextContent(
      'Excluded from the dependency projection: library components (3).',
    );
    expect(banner).toHaveTextContent('declared');
  });

  // tgt-4.8: a snapshot id is 64 characters without a space. Unbroken it is wider than a
  // narrow page and the page scrolls sideways. A layout is not computed here: the browser
  // check at 700 px is what holds the width.
  it('lets the snapshot id break where the page is narrow', async () => {
    await renderInTestApp(<SnapshotBanner provenance={passThrough} />);

    expect(screen.getByTestId('target-snapshot-id')).toHaveStyle({
      overflowWrap: 'anywhere',
    });
  });

  it('says so when no type is excluded', async () => {
    await renderInTestApp(
      <SnapshotBanner
        provenance={{
          snapshot: passThrough.snapshot,
          analysis: { excludedTypes: [], excludedCounts: {} },
        }}
      />,
    );

    expect(screen.getByTestId('target-excluded')).toHaveTextContent(
      'No component type is excluded from the dependency projection.',
    );
  });

  it('counts every excluded type, also one with no entity', async () => {
    await renderInTestApp(
      <SnapshotBanner
        provenance={{
          snapshot: passThrough.snapshot,
          analysis: {
            excludedTypes: ['library', 'website'],
            excludedCounts: { library: 3 },
          },
        }}
      />,
    );

    expect(screen.getByTestId('target-excluded')).toHaveTextContent(
      'library components (3), website components (0)',
    );
  });
});
