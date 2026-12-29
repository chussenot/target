#!/usr/bin/env bash
# Usage: run.sh <empty-work-dir>. Fetches public definitions, generates hostile
# inputs and runs the matrix. Nothing is written into the repository.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=${1:?work dir}
mkdir -p "$work/defs" "$work/adv"
cargo build --release --manifest-path "$here/Cargo.toml"
B=$here/target/release/api-parsing-spike
R=https://raw.githubusercontent.com
while read -r name url; do curl -sSfL -o "$work/defs/$name" "$url" || echo "fetch failed: $name"; done <<LIST
petstore3.json https://petstore3.swagger.io/api/v3/openapi.json
petstore3.yaml $R/swagger-api/swagger-petstore/master/src/main/resources/openapi.yaml
petstore2.json https://petstore.swagger.io/v2/swagger.json
petstore2.yaml https://petstore.swagger.io/v2/swagger.yaml
oai-webhook31.json $R/OAI/learn.openapis.org/main/examples/v3.1/webhook-example.json
github.json $R/github/rest-api-description/main/descriptions/api.github.com/api.github.com.json
github.yaml $R/github/rest-api-description/main/descriptions/api.github.com/api.github.com.yaml
stripe.yaml $R/stripe/openapi/master/openapi/spec3.yaml
k8s-swagger.json $R/kubernetes/kubernetes/master/api/openapi-spec/swagger.json
as2-streetlights.yml $R/asyncapi/spec/v2.6.0/examples/streetlights-kafka.yml
as2-simple.yml $R/asyncapi/spec/v2.6.0/examples/simple.yml
as3-streetlights.yml $R/asyncapi/spec/master/examples/streetlights-kafka-asyncapi.yml
as3-simple.yml $R/asyncapi/spec/master/examples/simple-asyncapi.yml
as3-reqreply.yml $R/asyncapi/spec/master/examples/websocket-gemini-asyncapi.yml
as3-adeo.yml $R/asyncapi/spec/master/examples/adeo-kafka-request-reply-asyncapi.yml
pubsub.proto $R/googleapis/googleapis/master/google/pubsub/v1/pubsub.proto
spanner.proto $R/googleapis/googleapis/master/google/spanner/v1/spanner.proto
compute.proto $R/googleapis/googleapis/master/google/cloud/compute/v1/compute.proto
longrunning.proto $R/googleapis/googleapis/master/google/longrunning/operations.proto
grpc-hello.proto $R/grpc/grpc/master/examples/protos/helloworld.proto
editions.proto $R/protocolbuffers/protobuf/main/editions/golden/test_messages_proto3_editions.proto
swapi.graphql $R/graphql/swapi-graphql/master/schema.graphql
github.graphql https://docs.github.com/public/fpt/schema.docs.graphql
LIST
python3 -I "$here/gen-hostile.py" "$work/adv"
r() {
  (ulimit -v 4000000; timeout 30 "$B" "$1" "$2" 2>/dev/null)
  c=$?
  [ $c -ne 0 ] && echo "$1 ${2##*/} EXIT=$c (134=abort, 124=timeout)"
}
for f in "$work"/{defs,adv}/*; do
  case $f in
    *.json) for m in json value saphyr; do r $m "$f"; done ;;
    *.yaml | *.yml) for m in saphyr saphyr-default yamlserde norway yvalue-saphyr yvalue-yamlserde; do r $m "$f"; done ;;
    *.proto) r proto "$f" ;;
    *.graphql) for m in apollo gqlparser; do r $m "$f"; done ;;
  esac
done
