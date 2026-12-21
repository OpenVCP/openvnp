# OpenVNP Roadmap

OpenVNP (Open Virtual Network Platform) é a camada SDN nativa e obrigatória
do ecossistema OpenVCP. O OpenVCP OS deve possuir dataplane SDN local mesmo
quando nenhum appliance externo OpenVNP estiver instalado. O appliance
OpenVNP fornece controle central, distribuição de políticas e edge networking;
ele não deve se tornar um ponto obrigatório de passagem de todo o tráfego.

Este roadmap separa planejamento de implementação: um item só será marcado
como concluído com código, contrato, testes e evidência de execução real.

## Princípios

- OpenVNP não duplica compute, storage ou multi-tenancy do OpenVCP/OpenCCP.
- OpenVCP continua operacional com o dataplane local quando o control plane
  externo estiver indisponível.
- OpenCCP é dono de organizações, VDCs e quotas comerciais; OpenVNP aplica
  políticas técnicas autorizadas.
- OVC é a única CLI oficial, usando o namespace `ovc net`.
- Não utilizar Incus para implementar rede.
- Não usar dados fictícios em produção; recursos ausentes respondem
  `NOT_IMPLEMENTED` ou `UNAVAILABLE`.
- Operações privilegiadas usam APIs autorizadas, mTLS, RBAC, confirmação,
  auditoria, reconciliação e rollback.

## Arquitetura alvo

| Plano | Responsabilidade | Implementação inicial |
|---|---|---|
| Management | API, autenticação, RBAC, inventário e auditoria | Go, PostgreSQL, OpenAPI |
| Control | Topologia, políticas, IPAM e reconciliação | Go modular, gRPC/mTLS |
| Data | Switching, routing, overlays e firewall | Rust, Linux netlink/nftables/OVS/OVN |
| Edge | Uplinks, BGP, NAT, VPN e gateways | Go/Rust, FRR e drivers explícitos |
| Observability | Métricas, logs, traces, flows e eventos | OpenTelemetry e OpenVCP Observability |

## Estado inicial

- [ ] Repositório e contratos OpenAPI/proto definidos.
- [ ] Auditoria dos repositórios OpenVCP, OpenCCP, OVC e Observability.
- [ ] Validação de kernel Alpine, musl, OpenRC, netlink, nftables e namespaces.
- [ ] Definição dos módulos canônicos compartilhados com OpenVCP.

## Fases

### v0.1.0  -  Foundation

- [ ] Network Engine Rust modular, com drivers Linux isolados.
- [ ] Control plane Go em monólito modular.
- [ ] Inventário real de interfaces, bridges, VLANs, namespaces e rotas.
- [ ] API REST/OpenAPI, proto interno, mTLS, RBAC e auditoria.
- [ ] Modo `standalone` integrado ao OpenVCP OS.
- [ ] Integração inicial com `ovc net` sem comandos fictícios.

### v0.2.0  -  Native Networking

- [ ] Linux Bridge, veth, TAP e VLAN 802.1Q.
- [ ] Associação segura de redes a VMs KVM e containers LXC.
- [ ] IPAM local, DHCP e DNS declarados por capacidades reais.
- [ ] Firewall local nftables com política deny-by-default.
- [ ] NAT local, persistência, reconciliação e rollback.
- [ ] Testes isolados com Linux Network Namespaces.

### v0.3.0  -  Distributed SDN

- [ ] Open vSwitch e OVSDB.
- [ ] OVN Northbound, Southbound, Northd e Controller.
- [ ] Geneve e VXLAN após validação no kernel Alpine.
- [ ] Logical switches, logical routers, ACLs, DHCP, DNS e IPAM central.
- [ ] Security Groups e isolamento entre domínios.
- [ ] Migração de workloads com preservação de conectividade testada.

### v0.4.0  -  OpenVNP Appliance

- [ ] Appliance Alpine com OpenRC, APK e identidade Mineral Iris.
- [ ] `openvnp-manager`, `openvnp-api`, `openvnp-sdn-controller`,
  `openvnp-network-engine` e `openvnp-reconciler` como módulos lógicos.
- [ ] Matrícula de hosts, topologia, transferência de autoridade e rollback.
- [ ] Modos `standalone`, `integrated` e `external`.
- [ ] Prevenção de split-brain e recuperação da última configuração válida.

### v0.5.0  -  Network Security

- [ ] Distributed Firewall e políticas versionadas.
- [ ] Security Groups, microsegmentação e proteção contra spoofing.
- [ ] Auditoria avançada, deny-by-default e testes de isolamento.
- [ ] IDS/IPS futuro com Suricata somente após validação de recursos.

### v0.6.0  -  Network Edge

- [ ] BGP, EVPN, VRF, ECMP e integração FRRouting.
- [ ] NAT, gateways, floating IP, WireGuard/IPsec e VPN.
- [ ] Load Balancer, QoS e failover de edge nodes.
- [ ] Integração com redes físicas sem comprometer a rede de gerenciamento.

### v0.7.0  -  Cloud Networking

- [ ] Integração com OpenCCP para redes por organização e VDC.
- [ ] Tenant Gateway, Provider Gateway e Network as a Service.
- [ ] Quotas, políticas, IP público sob demanda e métricas por organização.
- [ ] Provider Terraform reutilizando contratos canônicos.

### v1.0.0  -  Enterprise

- [ ] Alta disponibilidade validada com quorum e failover.
- [ ] Backup e restore do control plane em ambiente isolado.
- [ ] Atualizações assinadas, SBOM, checksums e rollback.
- [ ] Testes de interoperabilidade, desempenho e segurança documentados.

## QA obrigatório

- Go: `gofmt`, `go vet`, `go test`, `go test -race`, `govulncheck`.
- Rust: `cargo fmt`, `cargo test`, `cargo clippy`, `cargo audit`.
- OpenAPI/proto contract tests e integração PostgreSQL.
- Testes Alpine/OpenRC, namespaces, conectividade, isolamento e reboot.
- Testes privilegiados em ambiente isolado e autorizado.
- Não anunciar HA, DHCP, DNS, NAT, OVS/OVN ou BGP sem evidência real.

## Critérios de aceitação

1. Workloads autorizados comunicam-se pelas redes declaradas.
2. Redes e organizações distintas permanecem isoladas.
3. Configurações persistem após reinicialização.
4. Reconciliação recupera divergências sem duplicar recursos.
5. Alterações são auditadas e possuem rollback verificável.
6. O dataplane local continua funcional sem o appliance externo.
7. API, OVC e UI exibem somente capacidades realmente disponíveis.
