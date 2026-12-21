# OpenVNP  -  Open Virtual Network Platform

OpenVNP é a camada SDN nativa e obrigatória do ecossistema OpenVCP. Ele
implementa o dataplane local e, progressivamente, o control plane distribuído
de redes, políticas, roteamento, segurança e edge networking.

O OpenVCP continua sendo responsável por KVM/QEMU, LXC, storage e HCI. O
OpenCCP continua responsável por organizações, VDCs, multi-tenancy e quotas
comerciais. O OpenVNP executa as políticas técnicas de rede autorizadas por
esses componentes, sem duplicar seus domínios.

## Estado atual

O primeiro lote foi migrado do OpenVCP para o repositório canônico OpenVNP:

- inventário real de interfaces Linux e bridges;
- inventário de rotas do kernel;
- driver Linux Bridge local com socket administrativo privado;
- alterações de estado e MTU de interfaces com allowlist;
- inventário nftables em JSON;
- inventário de montagens procfs usado para diagnóstico de rede;
- testes unitários Rust herdados dos contratos nativos.

O lote ainda é deliberadamente limitado. VLAN, veth/TAP por workload, IPAM,
DHCP, DNS, NAT, OVS/OVN, overlays, BGP, EVPN, VPN e firewall distribuído
continuam `NOT_IMPLEMENTED` até possuírem drivers, contratos e testes reais.

## Arquitetura

```text
OpenVNP
├── control-plane/       Go: API, políticas, IPAM e reconciliação
├── engine/network-engine Rust: Linux networking e drivers SDN
├── agent/               Go: execução autenticada nos hosts OpenVCP
├── api/                 OpenAPI e Protobuf
├── integrations/        OpenVCP, OpenCCP, OVC e Observability
├── os/                  Alpine Linux, OpenRC e APK
├── tests/               namespaces, isolamento, contratos e E2E
└── ROADMAP.md
```

O engine deve rodar nativamente em Alpine Linux x86_64, musl e OpenRC. O
dataplane não depende de systemd ou Incus. Operações privilegiadas devem passar
por uma interface autorizada, com mTLS, RBAC, auditoria, validação, idempotência
e rollback.

## Build inicial

```sh
cd engine/network-engine
cargo test
cargo run -- interfaces
cargo run -- routes
cargo run -- firewall
```

`driver` abre o socket privado usado por componentes autorizados. Não execute
o driver em hosts de produção sem revisar permissões, capabilities, isolamento
da rede de gerenciamento e regras de firewall.

## Integração com OpenVCP

O OpenVCP deve consumir uma implementação canônica do Network Engine. Durante a
transição, os módulos correspondentes permanecem no OpenVCP para preservar
compatibilidade e permitir testes comparativos. A remoção da cópia legada só
ocorrerá após:

1. contratos OpenAPI/proto congelados;
2. testes Rust/Go e testes em Alpine aprovados;
3. integração com VMs KVM e containers LXC reais;
4. auditoria, rollback e observabilidade comprovados;
5. atualização do OpenVCP sem perda de conectividade de gerenciamento.

## Segurança e dados reais

Nenhuma tela, API ou métrica pode fabricar interfaces, redes, rotas ou estados.
Capacidades ausentes devem retornar `NOT_IMPLEMENTED` ou `UNAVAILABLE`. Testes
que alteram interfaces, bridges, namespaces ou rotas devem usar ambientes
isolados e autorizados.

## Roadmap

Consulte [ROADMAP.md](ROADMAP.md) para fases, dependências, critérios de
aceitação e releases planejadas.
