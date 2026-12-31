import { createPermission } from '@backstage/plugin-permission-common';

/**
 * Asked for every tool of TARGET, about users only: the framework never asks the policy about a
 * static token (ADR 0032). It decides who uses the tools, not who reads the graph, which the
 * proxy of the frontend plugin gives to every signed-in user.
 */
export const targetAnalysisReadPermission = createPermission({
  name: 'target.analysis.read',
  attributes: { action: 'read' },
});
