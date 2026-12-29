// Stands in for `target serve`: logs every request it receives as one JSON line.
const http = require('http');
http.createServer((req, res) => {
  console.log(JSON.stringify({ method: req.method, url: req.url, headers: req.headers }));
  res.writeHead(200, { 'content-type': 'application/json' });
  res.end(JSON.stringify({ snapshot: 'stub-snapshot', targets: [{ ref: 'resource:default/orders-db', blastRadius: 7 }] }));
}).listen(Number(process.env.PORT || 7210), '127.0.0.1');
