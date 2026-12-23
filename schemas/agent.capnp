# Internal RPC between the agent and external microservices.
#
# This is the wire contract behind `agent-tools::ServiceTransport`. Iteration 1
# ships the schema as the record of intent; code generation and the QUIC
# transport land with the first real service.

@0xd4c3b2a1f0e9d8c7;

struct CallRequest {
  service @0 :Text;    # registered service name
  method  @1 :Text;    # method on that service
  payload @2 :Data;    # method arguments, opaque to the gateway
}

struct Fault {
  code    @0 :UInt16;
  message @1 :Text;
}

struct CallReply {
  union {
    ok    @0 :Data;    # method result, opaque to the gateway
    fault @1 :Fault;
  }
}

interface ServiceGateway {
  call @0 (request :CallRequest) -> (reply :CallReply);
}
