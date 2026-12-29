import { discoveryApiRef, fetchApiRef, useApi } from '@backstage/frontend-plugin-api';
import { useEffect, useState } from 'react';

export const TargetsPage = () => {
  const discovery = useApi(discoveryApiRef);
  const { fetch } = useApi(fetchApiRef);
  const [result, setResult] = useState('loading');

  useEffect(() => {
    (async () => {
      const proxy = await discovery.getBaseUrl('proxy');
      const res = await fetch(`${proxy}/target/api/v1/targets?limit=5`);
      setResult(`${res.status} ${await res.text()}`);
    })().catch(e => setResult(String(e)));
  }, [discovery, fetch]);

  return <pre data-testid="target-result">{result}</pre>;
};
