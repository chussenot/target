import { renderInTestApp } from '@backstage/frontend-test-utils';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TargetApiError } from '../api';
import cursorGone from '../__testUtils__/recorded/problems/cursor-gone.json';
import noSnapshot from '../__testUtils__/recorded/problems/no-snapshot.json';
import notFound from '../__testUtils__/recorded/problems/not-found.json';
import unauthorized from '../__testUtils__/recorded/problems/unauthorized.json';
import { problem } from '../__testUtils__/api';
import { ProblemState } from './ProblemState';

const errorOf = (document: unknown) =>
  TargetApiError.fromResponse(problem(document));

describe('ProblemState', () => {
  it('says TARGET is unavailable when no answer came, and retries', async () => {
    const onRetry = jest.fn();
    await renderInTestApp(
      <ProblemState error={TargetApiError.unreachable()} onRetry={onRetry} />,
    );

    expect(screen.getByRole('alert')).toHaveTextContent('TARGET is unavailable');
    await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it('shows the title of the 503 problem when no snapshot is loaded yet', async () => {
    await renderInTestApp(
      <ProblemState error={await errorOf(noSnapshot)} onRetry={jest.fn()} />,
    );

    const alert = screen.getByRole('alert');
    expect(alert).toHaveTextContent('TARGET is unavailable');
    expect(alert).toHaveTextContent('No snapshot is loaded yet');
    expect(screen.getByRole('button', { name: 'Retry' })).toBeInTheDocument();
  });

  it('says access was refused for a 401 and shows nothing of the answer', async () => {
    await renderInTestApp(
      <ProblemState error={await errorOf(unauthorized)} onRetry={jest.fn()} />,
    );

    const alert = screen.getByRole('alert');
    expect(alert).toHaveTextContent('Access was refused');
    expect(alert).toHaveTextContent('Sign in to Backstage');
    expect(alert).toHaveTextContent('contact the operator');
    expect(alert).not.toHaveTextContent(/bearer|token/i);
  });

  it('says the data was refreshed for a 410 and offers a reload, not a retry', async () => {
    const onRetry = jest.fn();
    const onReload = jest.fn();
    await renderInTestApp(
      <ProblemState
        error={await errorOf(cursorGone)}
        onRetry={onRetry}
        onReload={onReload}
      />,
    );

    expect(screen.getByRole('alert')).toHaveTextContent('The data was refreshed');
    await userEvent.click(
      screen.getByRole('button', { name: 'Reload on the current snapshot' }),
    );
    expect(onReload).toHaveBeenCalledTimes(1);
    expect(onRetry).not.toHaveBeenCalled();
  });

  it('shows the title and the detail of a 404 as text', async () => {
    await renderInTestApp(
      <ProblemState error={await errorOf(notFound)} onRetry={jest.fn()} />,
    );

    expect(screen.getByRole('alert')).toHaveTextContent(
      'Not in the snapshot: `component:default/nope` is not an entity of the snapshot',
    );
  });

  it('shows markup in a problem detail as the characters it is made of', async () => {
    const error = await errorOf({
      type: 'urn:target:problem:not-found',
      title: 'Not in the snapshot',
      status: 404,
      detail: '<img src=x onerror=alert(1)> is not an entity',
    });
    const { container } = await renderInTestApp(
      <ProblemState error={error} onRetry={jest.fn()} />,
    );

    expect(screen.getByRole('alert')).toHaveTextContent(
      '<img src=x onerror=alert(1)> is not an entity',
    );
    expect(container.querySelector('img')).toBeNull();
  });
});
