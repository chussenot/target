export interface Config {
  /** The TARGET service the actions of the plugin `target` read. */
  target: {
    /**
     * The address of `target serve`, for example `http://target.target.svc:8080`. The proxy
     * endpoint of the frontend plugin names the same service: the two are set apart.
     */
    baseUrl: string;
    /**
     * The bearer token of the service, its `TARGET_API_TOKEN`.
     * @visibility secret
     */
    token: string;
  };
}
