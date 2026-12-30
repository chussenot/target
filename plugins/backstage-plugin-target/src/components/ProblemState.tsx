import { Alert, Button } from '@backstage/ui';
import type { TargetApiError } from '../api';

type Presentation = {
  status: 'danger' | 'warning' | 'info';
  title: string;
  description: string;
  action: string;
};

/**
 * The text of a failed request. A problem title and detail of the service are shown as text;
 * for a refused credential nothing of the answer is shown at all.
 */
function present(error: TargetApiError): Presentation {
  const said = [error.title, error.detail].filter(Boolean).join(': ');
  switch (error.kind) {
    case 'unauthorized':
      return {
        status: 'danger',
        title: 'Access was refused',
        description:
          'Sign in to Backstage. If you are signed in, contact the operator: the proxy credentials for TARGET were refused.',
        action: 'Retry',
      };
    case 'stale':
      return {
        status: 'info',
        title: 'The data was refreshed',
        description:
          'The service no longer holds the snapshot this view was computed from. Reload to see the current snapshot: nothing of the two is mixed.',
        action: 'Reload on the current snapshot',
      };
    case 'not-found':
      return {
        status: 'warning',
        title: 'Not found',
        description: said || 'TARGET does not know what was asked for.',
        action: 'Retry',
      };
    case 'invalid':
      return {
        status: 'warning',
        title: 'The request was refused',
        description: said || 'TARGET refused a parameter of the request.',
        action: 'Retry',
      };
    default:
      return {
        status: 'danger',
        title: 'TARGET is unavailable',
        description:
          said ||
          'The service could not be reached through the Backstage proxy.',
        action: 'Retry',
      };
  }
}

/**
 * The error state of a view: it replaces the data, never sits beside it. `onRetry` sends the
 * same request again; for a snapshot that is no longer held, `onReload` starts the view again
 * on the current one.
 */
export function ProblemState(props: {
  error: TargetApiError;
  onRetry: () => void;
  onReload?: () => void;
}) {
  const { error, onRetry, onReload } = props;
  const { status, title, description, action } = present(error);
  const onPress = error.kind === 'stale' ? (onReload ?? onRetry) : onRetry;

  return (
    <Alert
      role="alert"
      data-testid="target-problem"
      status={status}
      icon
      title={title}
      description={description}
      customActions={
        <Button variant="secondary" size="small" onPress={onPress}>
          {action}
        </Button>
      }
    />
  );
}
