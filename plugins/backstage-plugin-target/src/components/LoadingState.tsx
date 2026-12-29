import { Skeleton, VisuallyHidden } from '@backstage/ui';

/** The loading state of a view: it keeps the frame and says so to a screen reader. */
export function LoadingState(props: { what: string }) {
  return (
    <div role="status" data-testid="target-loading">
      <VisuallyHidden>Loading {props.what}</VisuallyHidden>
      <Skeleton width="100%" height={160} />
    </div>
  );
}
