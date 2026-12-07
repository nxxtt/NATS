# Plano de Implementação — `netscope`

> Teste de internet em Rust com diagnóstico profundo, análise de tráfego, múltiplos protocolos, monitoramento e benchmarks.

**Objetivo:** construir uma ferramenta CLI/TUI que mede vazão útil, vazão de aplicação, tráfego de transporte, latência, jitter, perda, DNS, TCP, TLS, TTFB, bufferbloat e características do tráfego, com resultados reproduzíveis, relatórios parciais, tipagem forte e testes abrangentes.

**Arquitetura:** workspace Rust com núcleo de domínio independente de I/O, adaptadores de protocolo e binário CLI/TUI. O runtime Tokio cuida de I/O, timers e orquestração; a agregação roda em task assíncrona; `spawn_blocking` cobre trabalho bloqueante pontual; uma thread dedicada existe apenas para pcap. A comunicação é feita por canais limitados e snapshots imutáveis.

**Stack principal:** Rust stable (Edition 2024), Tokio, Hyper, rustls, hickory-resolver, quinn, surge-ping, serde/toml, clap, ratatui, rand_chacha, uuid, time, async-trait, tracing, proptest e criterion. As dependências diretas e as features opcionais estão na seção 2.5; o alvo principal de uso é Windows 10/11 para usuário comum/técnico doméstico, com Linux e macOS suportados.

---

## 1. Escopo

### 1.1 O que o produto faz

- Executa um teste pontual completo (`run`): download, upload, latência idle e sob carga, DNS, TCP, TLS, TTFB, jitter, perda, bufferbloat e qualidade da medição.
- Separa vazão útil (`payload`), vazão de aplicação e tráfego de transporte por direção, além do tráfego no fio quando o pcap está disponível (run-level).
- Executa diagnóstico sem saturar o link (`diagnose`): resolução DNS, conexão TCP, handshake TLS, certificado, TTFB, ICMP, UDP opcional (com `--udp-target`) e, opcionalmente, traceroute.
- Monitora o link ao longo do tempo (`monitor`): probes periódicos leves, histórico em JSONL e thresholds.
- Compara protocolos e quantidades de streams (`bench`): execuções intercaladas com mediana, IQR, mínimo, máximo e eficiência de escala. Comparação entre servidores fica para depois do v1.
- Exporta resultado humano, JSON versionado e JSONL para monitoramento, inclusive quando o resultado é parcial.
- Oferece TUI opcional em tempo real, com feature `tui`.
- Tem como alvo principal de uso Windows 10/11 (Windows Terminal) por usuário comum/técnico doméstico; Linux e macOS são suportados. Recursos que exigem privilégio ou Npcap degradam sem bloquear o teste padrão.

### 1.2 Não-objetivos do v1

- Não é um sniffer genérico de rede. A captura pcap é opcional, restrita ao fluxo de teste e sem payload.
- Não mede sinal de Wi-Fi, interferência de RF ou qualidade de operadora.
- Não raspa servidores Ookla nem contorna termos de uso de terceiros.
- Não inclui servidor público próprio no v1; os testes usam servidores locais embutidos.
- Não inclui GUI web, dashboard central, Prometheus ou alertas por e-mail/webhook.
- Não usa machine learning para "diagnóstico automático"; os graus são heurísticas documentadas.
- Não controla o algoritmo de congestionamento do SO/QUIC; usa o padrão e, quando possível, registra a configuração.
- Não altera a quantidade de streams durante uma medição; comparações usam execuções separadas.
- Não emite veredito definitivo de gargalo do servidor; reporta sinais e um nível de confiança.
- Não exige Administrador nem Npcap no caminho padrão; pcap e traceroute são capacidades opcionais e ICMP degrada para TCP se for negado.
- Não é uma ferramenta corporativa gerenciada: proxy/PAC/NTLM/Kerberos, MSI/GPO e suporte oficial a TI ficam fora do v1.

### 1.3 MVP e versão completa

| Entrega | Conteúdo |
|---|---|
| **MVP (M0–M2)** | Config TOML, HTTP/1.1 download/upload, DNS/TCP/TLS/TTFB, ICMP com fallback, jitter/perda opcionais, modo duração/bytes, bufferbloat com critérios de validade, taxas separadas, variabilidade, análise de tráfego de aplicação, qualidade/limitações do servidor, relatório parcial, CLI humana/JSON |
| **Completo (M3–M6)** | HTTP/2, QUIC/HTTP3, UDP, traceroute, pcap, TUI, monitor, bench com streams, hardening e release |

---

## 2. Arquitetura

### 2.1 Workspace

```text
netscope/
├── Cargo.toml                    # workspace, lints, perfis
├── rust-toolchain.toml           # stable, Edition 2024
├── rustfmt.toml
├── deny.toml
├── README.md
├── LICENSE-MIT
├── LICENSE-APACHE
├── docs/
│   ├── arquitetura.md
│   ├── metodologia.md
│   ├── configuracao.md
│   └── testes.md
├── crates/
│   ├── netscope-core/            # domínio, config, estatística, engine
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── units.rs
│   │   │   ├── error.rs
│   │   │   ├── config/{mod.rs,raw.rs,validated.rs}
│   │   │   ├── plan.rs
│   │   │   ├── phase.rs
│   │   │   ├── sample.rs
│   │   │   ├── stats.rs
│   │   │   ├── report.rs
│   │   │   ├── quality.rs
│   │   │   ├── engine.rs
│   │   │   ├── traits.rs
│   │   │   └── aggregator.rs
│   │   ├── tests/
│   │   └── benches/
│   ├── netscope-net/             # adaptadores de protocolo e tráfego
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── http/{mod.rs,download.rs,upload.rs,timing.rs}
│   │   │   ├── dns.rs
│   │   │   ├── tcp.rs
│   │   │   ├── tls.rs
│   │   │   ├── icmp.rs
│   │   │   ├── quic.rs
│   │   │   ├── udp.rs
│   │   │   ├── traceroute.rs
│   │   │   ├── server.rs
│   │   │   └── traffic/{mod.rs,app.rs,pcap.rs}
│   │   └── tests/
│   ├── netscope-cli/             # binário `netscope`
│   │   ├── src/
│   │   │   ├── main.rs
│   │   │   ├── cli.rs
│   │   │   ├── commands/{run,diagnose,monitor,bench,config,completion}.rs
│   │   │   ├── output/{human.rs,json.rs,table.rs}
│   │   │   ├── tui/{mod.rs,app.rs,ui.rs,events.rs}
│   │   │   ├── store.rs
│   │   │   └── logging.rs
│   │   └── tests/
│   └── netscope-testkit/         # servidores locais, clock falso, estratégias
│       └── src/lib.rs
└── .github/workflows/ci.yml
```

**Por que workspace:** separa domínio puro, protocolos e interface; permite testar o núcleo sem rede e compilar a CLI sem features pesadas. `netscope-testkit` é `publish = false` e existe para evitar duplicação de servidores mock entre testes de integração e benchmarks.

### 2.2 Modelo de execução: Tokio + `spawn_blocking`

| Contexto | Responsabilidade | Justificativa |
|---|---|---|
| Runtime Tokio | I/O de rede, timers, probes assíncronos, orquestração, cancelamento | Operações concorrentes de rede e timeout |
| Task de agregação | Amostras brutas para IC, percentis, médias móveis, snapshots para a UI | 10 Hz com poucos streams é carga trivial; não justifica thread permanente |
| `spawn_blocking` | Cálculo final pesado (bootstrap/percentis com muitas amostras), append e flush de JSONL | Bloqueio pontual sem ocupar worker assíncrono |
| Thread `netscope-capture` | Captura pcap bloqueante e decodificação de metadados | API de captura é bloqueante e de longa duração; existe só com a feature `pcap` |
| Thread principal | `block_on` da CLI ou loop assíncrono da TUI | Dono do terminal e do ciclo de vida do processo |

**Regras de concorrência:**

- Nenhum `Arc<Mutex<_>>` no caminho quente. Estado compartilhado é imutável ou trocado por mensagem.
- Canais `tokio::sync` limitados dentro do runtime; a thread de captura pcap usa `blocking_send`/`try_send` no mesmo canal, sem `crossbeam-channel`.
- Amostras usam `try_send`; se o canal estiver cheio, a amostra é descartada e `dropped_samples` é incrementado. Medição nunca bloqueia por causa da UI.
- Totais de throughput vêm de contadores atômicos ou do `ThroughputOutcome` de cada probe, não da soma de amostras do canal. Descarte afeta a série da UI, não o resultado final.
- A UI recebe apenas o último snapshot (`watch`/canal de capacidade 1), não o histórico completo.
- `CancellationToken` é compartilhado por todas as fases; `Ctrl-C` cancela probes, fecha conexões e faz flush do histórico.
- Threads são nomeadas e têm `JoinHandle` monitorado; panic em worker vira erro interno, não trava o processo.
- Não criar thread permanente de estatística nem de persistência. Se profiling mostrar disputa de CPU ou deadline perdido, mover a agregação para thread atrás da mesma interface.
- Upload é streaming e com buffer limitado; não ajustar `SO_SNDBUF`/`SO_RCVBUF` por padrão. O controle de congestionamento é do SO/QUIC e apenas registrado quando disponível.

### 2.3 Fluxo de dados

```mermaid
flowchart LR
    CLI[CLI / TUI] -->|Command| Engine[Engine Tokio]
    Engine -->|async| Probes[HTTP / DNS / TCP / TLS / ICMP / QUIC / UDP]
    Probes -->|Sample| Sink[SampleSink]
    Sink -->|canal limitado| Agg[Task de agregação]
    Agg -->|UiSnapshot| UI[TUI]
    Agg -->|StatsSummary| Engine
    Engine --> Report[Report]
    Report --> Human[Saída humana]
    Report --> Json[JSON versionado]
    Pcap[Thread pcap opcional] -->|TrafficEvent| Engine
    Engine -->|Record| Store[spawn_blocking JSONL]
    Store --> Jsonl[(history.jsonl)]
```

### 2.4 Interfaces centrais

```rust
// netscope-core
pub trait Clock: Send + Sync + 'static {
    /// Timestamp monotônico compatível com `tokio::time`.
    fn now(&self) -> tokio::time::Instant;
}

#[async_trait::async_trait]
pub trait ThroughputProbe: Send + Sync {
    async fn download(
        &self,
        ctx: &ProbeContext,
        sink: &SampleSink,
        cancel: &CancellationToken,
    ) -> Result<ThroughputOutcome, ProbeError>;

    async fn upload(
        &self,
        ctx: &ProbeContext,
        sink: &SampleSink,
        cancel: &CancellationToken,
    ) -> Result<ThroughputOutcome, ProbeError>;
}

#[async_trait::async_trait]
pub trait LatencyProbe: Send + Sync {
    async fn measure(
        &self,
        ctx: &ProbeContext,
        sink: &SampleSink,
        cancel: &CancellationToken,
    ) -> Result<LatencySeries, ProbeError>;
}

#[async_trait::async_trait]
pub trait DnsProbe: Send + Sync {
    async fn lookup(
        &self,
        ctx: &ProbeContext,
        cancel: &CancellationToken,
    ) -> Result<DnsOutcome, ProbeError>;
}

pub struct Engine { /* ... */ }

impl Engine {
    pub async fn run(
        &self,
        plan: &TestPlan,
        cancel: CancellationToken,
    ) -> Result<Report, RunError>;
}

pub struct TestPlan {
    pub target: TargetSpec,
    pub protocol: ProtocolSelection,
    pub mode: TestMode,
    pub steps: Vec<Phase>,          // ordem efetiva: diagnóstico, idle, download, upload...
    pub streams: u8,
    pub duration: Duration,         // janela medida no modo duration; teto de segurança no modo bytes
    pub warmup: Duration,
    pub request_bytes: ByteCount,
    pub byte_targets: ByteTargets,
    pub byte_caps: ByteCaps,
    pub sample_interval: Duration,  // fonte; o ProbeContext recebe o efetivo da fase
    pub collect_samples: bool,      // --samples
    pub pcap: bool,                 // captura nesta execução; não é fase
}

pub struct ByteTargets { pub download: Option<ByteCount>, pub upload: Option<ByteCount> }
pub struct ByteCaps    { pub download: Option<ByteCount>, pub upload: Option<ByteCount> }

pub struct ByteBudget { /* AtomicU64: alvo e cap restantes */ }
pub enum BudgetGrant {
    Bytes(ByteCount),
    Exhausted(TerminationReason), // ByteTargetReached ou ByteCapReached
}

impl ByteBudget {
    /// min(want, restante do alvo, restante do cap); sem saldo vira Exhausted.
    pub fn reserve(&self, want: ByteCount) -> BudgetGrant;
    /// Devolve o que foi reservado e não transferido (corpo curto, erro, cancelamento).
    pub fn refund(&self, unused: ByteCount);
}

pub struct ProbeContext {
    pub target: TargetSpec,
    pub protocol: ProtocolSelection, // intenção; a negociação é do probe
    pub phase: Phase,
    pub stream: Option<StreamId>,
    pub request_bytes: ByteCount,
    pub sample_interval: Duration, // intervalo efetivo desta fase; warmup não amostra
    pub budget: Option<Arc<ByteBudget>>, // Some nas fases de throughput
    pub deadline: tokio::time::Instant,
    pub clock: Arc<dyn Clock>,
}

#[derive(Clone)]
pub struct SampleSink { /* tx + AtomicU64 */ }

pub enum Sample { Throughput(ThroughputSample), Latency(LatencySample) }

impl SampleSink {
    pub fn try_send(&self, sample: Sample) -> bool; // false = descartado
    pub fn dropped(&self) -> u64;
}

pub struct TransferBytes {
    pub payload: ByteCount,
    pub application: Option<ByteCount>, // medido em HTTP/1.1; None em HTTP/2 e HTTP/3
    pub transport: ByteCount,
}

pub struct DnsOutcome {
    pub series: LatencySeries,
    pub rcode: Option<DnsRcode>, // Some quando todas as respostas concordam; None só quando divergem
}

pub struct ThroughputOutcome {
    pub bytes: TransferBytes,
    pub effective_duration: Duration,
    pub requests: u32,
    pub reconnects: u32,
    pub ttfb: Option<PhaseStats>, // por stream; None em upload
    pub signals: Option<ResponseSignals>, // cache/encoding da primeira resposta; None sem resposta
    pub negotiated: ProtocolInfo, // protocolo realmente acordado
    pub termination: TerminationReason,
    pub server_confirmed_bytes: Option<ByteCount>,
    pub error: Option<PhaseError>, // falha no meio, com o parcial preservado
}

pub struct LatencySeries {
    pub samples: Vec<LatencySample>, // apenas RTTs concluídos
    pub method: MeasurementMethod,
    pub sent: u32,
    pub received: u32, // == samples.len()
    pub error: Option<PhaseError>, // falha parcial preserva as amostras
}
```

`TestPlan` é o plano de execução resolvido, não a `Config` inteira: a `Config` valida e constrói os adaptadores (`ip_family`, `insecure`, timeouts, resolver, trust store, política de caps), enquanto o `TestPlan` carrega o que varia por execução ou combinação do `bench` — alvo, protocolo, fases, streams, janelas, bytes, amostragem e `pcap`. `steps` codifica os toggles de diagnóstico (`dns`, `icmp`, `tcp_connect`, `tls`, `ttfb`, `bufferbloat`); `tcp_target`, `udp_target`, `dns_compare` e `traceroute` são do `diagnose` e não entram aqui. Os probes não recebem `Config`. `cancel` continua parâmetro separado, e `deadline` já reflete o timer da fase. `Clock` no `ProbeContext` serve só para timestamps de amostras; prazos continuam em `tokio::time`. `TestPlan.sample_interval` é a fonte da amostragem: o `ProbeContext` recebe o intervalo efetivo da fase, e o warmup não amostra. No modo `bytes`, `duration` é apenas o teto de segurança; a janela medida é o que o alvo permitir.

`ThroughputOutcome` é por stream/fase: uma chamada do probe é uma stream, e o `DirectionReport` soma as chamadas da fase. `bytes` discrimina payload, aplicação e transporte; `DirectionReport.bytes` é `bytes.payload`, `DirectionReport.application_bytes` é `bytes.application` (mesmo gate do agregado de `rates.application`) e `DirectionReport.transport_bytes` soma `bytes.transport` de todas as streams; cada taxa deriva do contador correspondente — sem contador de aplicação, `TransferRates.application` é `None`, e no agregado ele só é `Some` se alguma stream tem payload positivo e todas as positivas mediram. `requests`/`reconnects` alimentam `DirectionReport`; `ttfb` vira `StreamReport.ttfb`. O warmup é uma chamada separada (`DownloadWarmup`/`UploadWarmup`), então `DirectionReport.warmup_bytes` vem do `bytes.payload` do outcome de warmup, sem campo extra; `requests`/`reconnects` excluem o warmup e seu TTFB e seus sinais de resposta não são reportados. `negotiated` registra o protocolo realmente acordado; `StreamReport.negotiated` é `Option<ProtocolInfo>` e fica `None` quando a stream falha antes de DNS/TCP/TLS/ALPN. `DirectionReport.protocol` é o primeiro `Some` por `stream_id` dentro da direção; `Report.protocol` segue a ordem fixa download e depois upload e fica `None` se nenhuma direção negociou, enquanto `MonitorRecord.protocol` reflete só o download do probe e fica `None` se ele não negociou. Um probe que já produziu medição retorna `Ok` mesmo com falha no meio: `termination = Error` e `error` preservam bytes, TTFB e contadores. `Err(ProbeError)` significa “nada foi medido” (DNS/TCP/TLS/ALPN); o engine sintetiza a stream com zero bytes, `negotiated: None` e o erro convertido em `PhaseError`.

O `ByteBudget` é por direção e compartilhado entre streams: `reserve` desconta do alvo e do cap, `refund` devolve o grant não transferido, e o saldo conta apenas payload. Sem alvo, o `ByteBudget` só limita o cap; sem cap, só o alvo. No modo `duration` o warmup usa um orçamento só de cap; no modo `bytes` o alvo também inclui o warmup, então o warmup desconta dos dois. O orçamento medido nasce com `cap_restante = cap − warmup_bytes` e, no modo bytes, `alvo_restante = alvo − warmup_bytes`. `Exhausted` carrega `ByteCapReached` quando o cap zera (prevalece) e `ByteTargetReached` quando só o alvo zera.

`LatencySeries` conta tentativas e respostas: timeout não vira `LatencySample` nem `Duration::ZERO`; `received == samples.len()`, `n = received`, `loss = (sent - received) / sent` para ICMP/UDP e `loss_ci` usa Wilson com `sent >= 30`. Se `received = 0`, a fase falha (`stats = None` + `error`), então 100% de perda não gera `loss = 100%` no v1. `LatencySeries.error` registra falha parcial sem descartar as amostras já obtidas; `LatencyProbe::measure` recebe o `SampleSink` e emite `Sample::Latency`. `DnsProbe::lookup` devolve `DnsOutcome`, que embrulha a mesma `LatencySeries` e acrescenta `rcode`.

O `SampleSink` é `Clone + Send + Sync` e encapsula o canal para a agregação e o contador de descartes. Os probes não conhecem a UI nem o formato de saída. Timers usam `tokio::time::sleep`/`timeout`; o `Clock` serve para timestamps de amostras, não para prazos. Testes usam `TestClock` para timestamps e `start_paused` para timers. Para o IC bootstrap, o agregador mantém em memória as amostras brutas de latência e os blocos de 1s de throughput durante a execução; histogramas sozinhos não permitem reamostragem. O `Report` padrão carrega só os resumos; `--samples` é que inclui as séries temporais.

### 2.5 Dependências e features

O plano lista apenas dependências diretas. Versões exatas e a árvore transitiva ficam no `Cargo.toml`/`Cargo.lock`; o `T0.1` cria o manifesto a partir desta seção. O alvo principal é Windows 10/11 para uso pessoal; Linux e macOS continuam suportados.

**Política**

- `thiserror` nas bibliotecas; `anyhow` apenas no binário.
- Features opcionais: `http2`, `pcap`, `quic`, `tui`, `traceroute` e `udp`. O build padrão no Windows não exige Npcap nem Administrador.
- `http2` e `tui` são default; `pcap`, `quic`, `traceroute` e `udp` não são. `--no-default-features` gera binário CLI-only.
- ICMP é tentado sem pré-checar elevação; se a criação do socket falhar por permissão, o método cai para `TcpConnect` com a limitação `IcmpUnavailable` e o warning `IcmpFallback`. Nunca solicitar UAC só para medir latência.
- Traceroute e pcap são avançados/opt-in: o traceroute raw pode exigir Administrador; pcap exige o SDK do Npcap para compilar e o driver Npcap para capturar; não entram no caminho padrão.
- TLS usa o trust store do usuário no Windows via `rustls-native-certs`, com fallback para `webpki-roots`; uma CA instalada apenas em `LocalMachine` pode não ser lida. Um único crypto provider: `ring` (melhor para build Windows; `aws-lc-rs` só com requisito de FIPS/performance).
- Hyper 1.x alinhado com `http 1.x`, `http-body-util 0.1` e `hyper-util 0.1`.
- Upload streaming usa `tokio-stream`; não adicionar `futures-util` só para isso.
- `socket2` só entra se o traceroute precisar de raw socket/keepalive/dual-stack; não usar para `SO_SNDBUF`/`SO_RCVBUF`.
- `async-trait` fica porque os traits são usados como `dyn`; se isso mudar, remover.
- `hdrhistogram` fica fora do MVP: as amostras brutas bastam para IC e percentis. Reavaliar apenas em monitoramento longo.
- `serde_path_to_error` só entra se o erro de config precisar do caminho exato do campo.
- Não listar transitivas (`libc`, `windows-sys`, `pin-project-lite`, `tower-service` etc.); elas não são decisão de arquitetura.

**Encaminhamento de features na CLI**

O binário fica em `netscope-cli`; sem forwarding, `cargo build -p netscope-cli --features http2` não liga a feature em `netscope-net`:

```toml
[features]
default = ["http2", "tui"]
http2 = ["netscope-net/http2"]
quic = ["netscope-net/quic"]
udp = ["netscope-net/udp"]
traceroute = ["netscope-net/traceroute"]
pcap = ["netscope-net/pcap"]
tui = ["dep:ratatui", "dep:crossterm"]
```

- O CI compila a CLI com `-p netscope-cli --features ...`; `--workspace --features x` não propaga a feature para crates que não a declaram e falha com “feature not found” em builds futuros.
- `netscope-net` declara cada feature com `dep:` para que a dependência opcional não vire feature implícita.

**Inventário de dependências diretas**

| Grupo | Crates | Quando entra |
|---|---|---|
| Core | `thiserror`, `serde`, `toml`, `humantime`, `humantime-serde`, `url`, `uuid`, `time`, `rand`, `rand_chacha`, `async-trait`, `tokio`, `tokio-util`, `tracing` | Sempre |
| Rede | `bytes`, `http`, `hyper`, `hyper-util`, `http-body-util`, `tokio-stream`, `rustls`, `hyper-rustls`, `x509-parser`, `rustls-native-certs`, `webpki-roots`, `hickory-resolver`, `surge-ping` | Sempre |
| CLI | `anyhow`, `clap`, `clap_complete`, `serde_json`, `tracing-subscriber`, `ratatui`, `crossterm` | Sempre; `ratatui`/`crossterm` só com `tui` |
| Opcionais | `quinn`, `h3`, `h3-quinn` (`quic`); `pcap` (`pcap`); `socket2` (`traceroute`) | Pelas features |
| Testes | `tempfile`, `tokio-test`, `axum`, `rcgen`, `tokio-rustls`, `assert_cmd`, `predicates`, `serial_test`, `proptest`, `criterion` | Dev/testkit |
| Ferramentas | `cargo-deny`, `cargo-llvm-cov`; `rustfmt`/`clippy` via toolchain | CI |

**Windows: decisões para uso pessoal**

- O teste padrão não pede elevação. ICMP é tentado primeiro; se o socket for negado, TCP connect e aviso. Não pré-checar elevação.
- `pcap` fica fora do build padrão e do MVP; quem quiser habilita a feature, instala o SDK para compilar e o driver Npcap para capturar. O CI Windows compila sem `pcap`.
- `traceroute` é avançado e pode exigir Administrador; fica fora do caminho padrão.
- TUI funciona no Windows Terminal; em console sem suporte a ANSI/TTY ou UTF-8, `--tui` falha com mensagem clara e a saída humana continua disponível.
- `rustls-native-certs` usa o trust store do usuário; `webpki-roots` é fallback determinístico. CA instalada apenas em `LocalMachine` não é garantida; suporte corporativo não é objetivo do v1.
- `ring` é o provider padrão do rustls; evita CMake/NASM no build Windows.
- O primeiro uso pode disparar o prompt do Windows Defender Firewall para o binário; documentar e não tentar contornar.
- `tokio::signal::ctrl_c` cobre o cancelamento; o histórico JSONL é fechado com flush.

---

## 3. Modelo de domínio e tipagem forte

### 3.1 Unidades e identificadores

```rust
pub struct BitsPerSecond(u64);
pub struct ByteCount(u64);
pub struct Millis(u64);
pub struct SignedMillis(i64);  // deltas de latência, podem ser negativos
pub struct Percent(f64);      // validado em 0.0..=100.0
pub struct Ratio(f64);        // validado em 0.0..=1.0
pub struct Cv(f64);           // coeficiente de variação, validado >= 0.0
pub struct OverheadRatio(f64); // validado >= 1.0
pub struct Efficiency(f64);    // validado >= 0.0
pub struct TestId(Uuid);
pub struct StreamId(NonZeroU8);
pub struct Sequence(u64);

pub enum TransportProtocol { Tcp, Udp, Quic, Icmp }
pub enum ApplicationProtocol { Http1, Http2, Http3, Dns, Tls, None }
pub enum MeasurementMethod {
    DnsLookup,
    IcmpEcho,
    TcpConnect,
    TlsHandshake,
    QuicHandshake,
    UdpEcho,
    HttpTtfb,
}
pub enum ProtocolSelection { Auto, Http1, Http2, Http3 }

pub struct ProtocolInfo {
    pub transport: TransportProtocol,
    pub application: ApplicationProtocol,
    pub congestion_control: Option<String>, // TCP/QUIC, quando o SO ou a pilha informar
}

pub enum Phase {
    ResolveDns,
    TcpConnect,
    TlsHandshake,
    QuicHandshake,
    Ttfb,
    Icmp,
    UdpEcho,
    IdleLatency,
    DownloadWarmup,
    Download,
    UploadWarmup,
    Upload,
    LoadedLatency,
    Diagnostics,
    Done,
}

pub enum TestMode { Duration, Bytes }
pub enum TerminationReason {
    DurationElapsed,
    ByteTargetReached,
    ByteCapReached,
    ServerEnded,
    Error,
    Cancelled,
}
pub enum ReportStatus { Complete, Partial, Failed, Cancelled }
pub enum Confidence { High, Medium, Low }
```

**Invariantes:**

- `Percent`, `Ratio` e `Cv` nunca contêm `NaN` ou `Inf`; a construção falha. `Cv` pode passar de 1.
- `BitsPerSecond` é sempre decimal (1 Mbps = 1.000.000 bits/s). `ByteCount` é sempre bytes.
- Tempo interno usa `Duration` e `tokio::time::Instant`; timestamps serializados usam RFC 3339.
- Diagnósticos indisponíveis usam `Option<T>`, nunca sentinelas como `-1` ou `0`. Zero é válido para perda e para jitter de RTT constante; `None` significa “não medido”.
- `ProtocolInfo` separa transporte e aplicação e registra o controle de congestionamento quando disponível; o método de medição fica em `LatencyStats.method` e `PhaseDiagnostics.method`. Não existe um enum único que misture HTTP/3 com ICMP.
- `TestMode` define se o teste termina por duração ou por quantidade de bytes; `TerminationReason` registra o motivo real.
- Amostras carregam `Phase` e tempo decorrido; amostras de latência carregam `MeasurementMethod`; amostras por stream carregam `StreamId`, e as agregadas usam `None`. O consumidor não precisa inferir contexto.

### 3.2 Configuração em duas camadas

```rust
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawConfig { /* campos opcionais, com defaults */ }

#[derive(Debug, Clone)]
pub struct Config { /* campos obrigatórios e já validados */ }

impl TryFrom<RawConfig> for Config {
    type Error = ConfigError;
    fn try_from(raw: RawConfig) -> Result<Self, Self::Error>;
}
```

- `RawConfig` existe só para desserialização; `Config` é o tipo usado pelo resto do código.
- `deny_unknown_fields` em todos os structs de configuração transforma erro de digitação em erro claro.
- Erros de validação acumulam o caminho do campo (`test.streams`, `server.download_url`) e o motivo.
- `test.mode = "duration" | "bytes"`, com default `duration`.
- `duration` é a janela medida e **não inclui** `warmup`; no modo `bytes`, é apenas o teto de segurança. O tempo total é `warmup + duration`.
- Modo `duration`: `duration` entre 1s e 300s; `download_bytes` e `upload_bytes` são ignorados; `max_download_bytes` e `max_upload_bytes` continuam valendo como teto total, incluindo o warmup.
- `warmup` fica entre 0s e metade de `duration` nos dois modos; `warmup = 0` é válido. No modo `bytes`, `duration` é o teto de segurança e o limite existe para o warmup não consumir o teto inteiro.
- Modo `bytes`: `download_bytes` e `upload_bytes` são **agregados por direção** e **incluem o warmup**; cada stream para quando o orçamento global da direção acaba. Os valores devem ser maiores que zero e menores ou iguais aos respectivos tetos. Se o warmup esgotar o alvo, a janela medida fica vazia e o resultado é `ShortMeasurement`.
- `request_bytes` (default `"25MB"`) é o tamanho de cada requisição de download no modo duração e o valor de `{bytes}`; no modo bytes, cada requisição usa `min(request_bytes, restante)`. Se `download_url` não contém `{bytes}`, a URL é usada como está e o servidor decide o tamanho; o orçamento continua contando os bytes reais.
- O cap é política por host resolvido, não por nome de preset: `speed.cloudflare.com` usa `200MB`/`100MB` por default e recusa acima de `2GB`/`1GB`; um host custom aceita `max_*_bytes` opcional, e a ausência significa sem cap. Os campos são `Option<ByteCount>`; o default só é preenchido para host público.
- O cap conta bytes de warmup; `DirectionReport.warmup_bytes` registra quanto foi gasto antes da janela medida. No modo duração o orçamento medido é `cap - warmup_bytes`; no modo bytes, alvo e cap são descontados pelo warmup (`alvo - warmup_bytes` e `cap - warmup_bytes`).
- `protocol` no `run` aceita apenas `auto | http1 | http2 | http3`; TCP connect e UDP echo pertencem ao `diagnose` (`diagnostics.tcp_target`; UDP exige `diagnostics.udp` e `udp_target`).
- `latency_target = "auto"` resolve para o host e a porta efetivos de `download_url`; um alvo explícito (`host` ou `host:port`) tem o host usado como está e, sem porta, herda a porta efetiva de `download_url` (443 em `https` sem porta, 80 em `http` sem porta). 443 não é default universal.
- `server.preset = "custom"` exige `download_url` e `upload_url` explícitas; preset desconhecido é erro. O `--server`, flag global, é aplicado depois do TOML e antes da validação, substituindo o pacote do preset.
- `download_url` e `upload_url` devem ter o mesmo host **e o mesmo esquema** no v1 (comparação case-insensitive; portas e caminhos podem diferir); se diferirem, o erro aponta `server.upload_url`. Um único SNI cobre download e upload, e não há upload HTTPS contra download HTTP. Se os hosts ou esquemas precisarem diferir no futuro, entram `download_sni`/`upload_sni` e verificações separadas.
- `server.sni` é `Option<String>`, default `None`. O valor explícito é validado como hostname (sem esquema, porta ou IP literal). O SNI efetivo vem, nesta ordem: valor explícito no TOML → SNI do pacote do preset quando `--server cloudflare` → host de `download_url`, **somente** quando a URL é `https://` e o host é um nome. Com `http://` ou host IP, o efetivo é `None`; HTTPS por IP verifica o IP/SAN sem SNI. Um `server.sni` explícito com `download_url` em `http://` ou em host IP é erro de validação (exit 2), porque não há SNI a enviar; a checagem ocorre depois de preset/`--server` e antes de abrir sockets. `--server custom` não injeta SNI nem apaga um valor explícito. Divergência entre o SNI efetivo e o host de `download_url` gera warning `SniMismatch` (com SNI e host na mensagem), não erro.
- `diagnostics.udp` tem default `false`; `--udp-target <host:port>` liga o probe UDP só naquela execução e vence o config. `udp = true` exige `udp_target` preenchido, senão erro de validação; a presença de `udp_target` sozinha não liga o probe. `diagnostics.tcp_target` cai para o host e a porta efetivos de `download_url` quando omitido (443 em `https` sem porta, 80 em `http` sem porta).
- `bench.protocols` é lista não vazia de `http1 | http2 | http3`, sem duplicatas; `bench.streams` é uma cadeia de dobramento: estritamente crescente, cada valor = 2 × o anterior, entre 1 e 64 (ex.: `[1, 2, 4, 8]`). Lista de um elemento é válida e produz `efficiency: None`.
- `monitor.probe_duration` fica entre 1s e 60s; `monitor.probe_bytes` é `Option<ByteCount>`: ausente no TOML usa `100MB`, `"none"`/`"unlimited"` desliga o teto e zero é inválido. Quando `Some`, o probe termina no primeiro de `probe_duration` ou `probe_bytes`; `None` termina só por duração. `monitor.latency_samples >= 10` (default 30); `monitor.min_download`, `max_latency` e `max_loss` são opcionais. `min_download` é avaliado quando `termination != Error | Cancelled` e `effective_duration >= 0,5s`, inclusive com cap; janela curta gera warning.
- `streams` entre 1 e 64. No `run`, `--streams` aceita um único valor; no `bench`, `bench.streams` é uma lista.
- `sample_interval` fica entre 100ms e 1s e não pode exceder `duration`; no `monitor`, também não excede `probe_duration`. O teto de 1s garante ao menos uma amostra por bloco de 1s; fora da faixa é erro, sem clamp.
- `latency_target`, `diagnostics.tcp_target`, `diagnostics.udp_target` e `diagnostics.dns_server` usam um parser único `host[:porta]`: IPv6 literal entre colchetes, sem esquema/caminho/credenciais, porta entre 1 e 65535. `latency_target` aceita `auto`; `tcp_target` herda a porta efetiva quando omitida; `udp_target` exige porta; `dns_server` usa 53 quando omitida. Sintaxe inválida é erro de validação (exit 2) antes de qualquer socket; falha de resolução ou conexão em runtime continua erro de fase (3/5).
- Upload usa chunks fixos de 64 KiB e uma janela em voo de no máximo 4 chunks; o corpo nunca é alocado inteiro.
- URLs apenas `http`/`https`, sem credenciais embutidas.
- A validação ocorre em `TryFrom<RawConfig> for Config`, antes de qualquer socket; não há `Config::validate()` separado. Nenhum valor é ajustado silenciosamente (clamp).

### 3.3 Erros

```rust
#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    #[error("falha ao ler {}: {source}", path.display())]
    Io { path: PathBuf, source: std::io::Error },
    #[error("TOML inválido em {}: {source}", path.display())]
    Parse { path: PathBuf, source: toml::de::Error },
    #[error("configuração inválida: {errors:?}")]
    Invalid { errors: Vec<FieldError> },
}

pub struct FieldError {
    pub field: String,
    pub reason: String,
}

#[derive(thiserror::Error, Debug)]
pub enum ProbeError {
    #[error("timeout na fase {phase:?}")]
    Timeout { phase: Phase },
    #[error("DNS falhou: {0}")]
    Dns(String),
    #[error("conexão TCP falhou: {0}")]
    Connect(String),
    #[error("handshake TLS falhou: {0}")]
    Tls(String),
    #[error("HTTP retornou status {0}")]
    HttpStatus(u16),
    #[error("servidor limitou a taxa (status {status}, retry-after {retry_after:?})")]
    RateLimited { status: u16, retry_after: Option<Duration> },
    #[error(
        "resposta truncada: esperado {} bytes, recebido {} bytes",
        expected.get(),
        received.get()
    )]
    Truncated { expected: ByteCount, received: ByteCount },
    #[error("permissão negada para {0}")]
    PermissionDenied(&'static str),
    #[error("operação cancelada")]
    Cancelled,
    #[error("protocolo não suportado nesta build: {0}")]
    Unsupported(&'static str),
}

#[derive(thiserror::Error, Debug)]
pub enum RunError {
    #[error("protocolo não suportado nesta build: {0}")]
    Unsupported(&'static str),
    #[error("falha de I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("erro interno: {0}")]
    Internal(String),
}
```

`anyhow` fica restrito ao binário. Bibliotecas usam enums tipados para que o chamador decida entre degradar, repetir ou falhar.

### 3.4 Relatório

```rust
pub struct Report {
    pub schema_version: u16,
    pub test_id: TestId,
    pub started_at: time::OffsetDateTime,
    pub target: TargetSummary,
    pub protocol: Option<ProtocolInfo>, // download e depois upload; None se nenhuma direção negociou
    pub mode: TestMode,
    pub status: ReportStatus,
    pub throughput: Option<ThroughputReport>,
    pub latency: Option<LatencySeriesReport>,
    pub diagnostics: Option<DiagnosticsReport>,
    pub traffic: Option<TrafficReport>,
    pub bufferbloat: Option<BufferbloatReport>,
    pub quality: QualityReport,
    pub errors: Vec<PhaseError>,
    pub warnings: Vec<Warning>,
    pub samples: Option<SampleSeries>, // apenas com --samples
}

pub struct ThroughputReport {
    pub download: Option<DirectionReport>,
    pub upload: Option<DirectionReport>,
}

pub struct DirectionReport {
    pub requested_duration: Duration,
    pub effective_duration: Duration, // wall-clock da janela medida (ver 4.2)
    pub bytes: ByteCount, // payload; taxas derivam de TransferBytes
    pub application_bytes: Option<ByteCount>, // bytes.application; mesmo gate de rates.application
    pub transport_bytes: ByteCount, // soma de bytes.transport das streams
    pub warmup_bytes: ByteCount, // contabilizado no cap; fora da janela medida
    pub rates: TransferRates,
    pub protocol: Option<ProtocolInfo>, // primeiro Some por stream_id nesta direção
    pub steady_state: Option<BitsPerSecond>, // None sem bloco completo de 1s
    pub peak: Option<BitsPerSecond>,         // None sem bloco completo de 1s
    pub ramp_up: Option<Duration>,
    pub variability: Option<ThroughputVariability>, // None sem bloco completo de 1s
    pub streams: Vec<StreamReport>,
    pub fairness: Option<Ratio>,
    pub termination: TerminationReason, // precedência da direção; ver 4.2
    pub requests: u32,
    pub reconnects: u32,
    pub server_confirmed_bytes: Option<ByteCount>,
}

pub struct TransferRates {
    pub payload_goodput: BitsPerSecond,
    pub application: Option<BitsPerSecond>, // HTTP/1.1; no agregado, Some só se todas as streams com payload mediram
    pub transport_payload: BitsPerSecond,   // fronteira do socket, via CountingIo
}

pub struct ThroughputVariability {
    pub n: u32,
    pub min: BitsPerSecond,
    pub max: BitsPerSecond,
    pub p10: BitsPerSecond,
    pub p90: BitsPerSecond,
    pub cv: Cv,
    pub discarded_samples: u64,
    pub ci95: Option<Interval<BitsPerSecond>>,
    pub ci_reason: Option<String>,
}

pub struct StreamReport {
    pub stream_id: StreamId,
    pub negotiated: Option<ProtocolInfo>, // protocolo desta stream; None se falhou antes de negociar
    pub bytes: ByteCount,
    pub application_bytes: Option<ByteCount>,
    pub transport_bytes: ByteCount,
    pub effective_duration: Duration,
    pub rates: TransferRates,
    pub ttfb: Option<PhaseStats>, // None em upload ou quando não medido
    pub signals: Option<ResponseSignals>, // headers de cache/encoding; None sem resposta
    pub requests: u32,
    pub reconnects: u32,
    pub termination: TerminationReason,
    pub error: Option<PhaseError>,
}

pub struct ResponseSignals {
    pub age: Option<u64>,
    pub cache_status: Option<String>, // CF-Cache-Status ou X-Cache normalizado
    pub content_encoding: Option<String>,
}

pub struct LatencySeriesReport {
    pub idle: Option<LatencyStats>,
    pub loaded_down: Option<LatencyStats>,
    pub loaded_up: Option<LatencyStats>,
}

pub struct LatencyStats {
    pub method: MeasurementMethod,
    pub sent: u32,
    pub n: u32, // == received
    pub min: Duration,
    pub p50: Duration,
    pub p90: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub max: Duration,
    pub jitter_mad: Option<Duration>,
    pub loss: Option<Percent>,
    pub loss_ci: Option<Interval<Percent>>,
    pub loss_ci_reason: Option<String>,
    pub ci95: Option<LatencyCi>,
    pub ci_reason: Option<String>,
}

pub struct LatencyCi {
    pub p50: Interval<Duration>,
    pub p95: Interval<Duration>,
    pub p99: Interval<Duration>,
}

pub struct Interval<T> {
    pub lower: T,
    pub upper: T,
    pub level: Percent,
}

pub struct BufferbloatReport {
    pub download: Option<BufferbloatDirection>,
    pub upload: Option<BufferbloatDirection>,
}

pub struct BufferbloatDirection {
    pub idle: Option<LatencyStats>, // None se a série idle não mediu
    pub loaded: Option<LatencyStats>, // None se a série sob carga não mediu
    pub delta_p50: Option<SignedMillis>,
    pub delta_p95: Option<SignedMillis>,
    pub delta_p99: Option<SignedMillis>,
    pub grade: Option<BufferbloatGrade>,
    pub status: BufferbloatStatus,
    pub tail_warning: bool, // false quando loaded é None
    pub saturated_for: Option<Duration>,
    pub load_fraction: Option<Ratio>,
    pub notes: Vec<String>,
}

pub enum BufferbloatGrade { A, B, C, D, F }
pub enum BufferbloatStatus { Valid, Inconclusive }

pub struct QualityReport {
    pub confidence: Confidence,
    pub limitations: Vec<Limitation>,
    pub notes: Vec<String>,
}

pub struct Limitation {
    pub kind: LimitationKind,
    pub severity: Severity,
    pub detail: String,
}

pub enum LimitationKind {
    RateLimited,
    ServerError,
    Truncated,
    SlowTtfb,
    StreamPlateau,
    CacheCdn,
    UnexpectedEncoding,
    Underload,
    ShortMeasurement,
    ByteCapReached,
    FewSamples,
    MixedMethods,
    DiscardedSamples,
    IcmpUnavailable,
    PcapUnavailable,
    PcapIncomplete,
    EmptyBody,
}

pub enum Severity { Info, Warning, Severe }

pub struct PhaseError {
    pub phase: Phase,
    pub stream: Option<StreamId>,
    pub kind: ErrorKind,
    pub message: String,
}

pub enum ErrorKind {
    Timeout,
    Dns,
    Connect,
    Tls,
    HttpStatus,
    RateLimited,
    Truncated,
    Decode,
    PermissionDenied,
    Cancelled,
    Unsupported,
    Other,
}

pub struct Warning {
    pub code: WarningCode,
    pub message: String,
}

pub enum WarningCode {
    ServerLimitSuspected,
    ShortMeasurement,
    FewSamples,
    MixedMethods,
    DiscardedSamples,
    IcmpFallback,
    PcapUnavailable,
    ByteCapReached,
    SniMismatch,
    TlsSkipped,
    EmptyPayload,
    DnsInconsistentRcode,
}

pub struct TargetSpec {
    pub preset: Option<String>, // chave aplicada: cloudflare/custom; None sem preset
    pub server: String, // rótulo humano derivado; nunca usado para URL/cap/SNI
    pub download_url: String, // template configurado, com ou sem `{bytes}`
    pub upload_url: String,
    pub latency_target: String,
    pub sni: Option<String>, // SNI efetivo; None para http:// ou host IP
    pub dns_server: Option<String>,
}

pub struct TargetSummary {
    #[serde(flatten)]
    pub spec: TargetSpec,
    pub download_url_resolved: Option<String>, // None quando nenhum download foi pedido (ex.: diagnose)
}

pub struct DiagnosticsReport {
    pub schema_version: u16,
    pub started_at: time::OffsetDateTime,
    pub target: TargetSummary,
    pub status: ReportStatus,
    pub dns: Option<DnsDiagnostics>,
    pub tcp: Option<PhaseDiagnostics>,
    pub tls: Option<TlsDiagnostics>,
    pub ttfb: Option<PhaseDiagnostics>,
    pub icmp: Option<LatencyStats>,
    pub udp: Option<LatencyStats>,
    pub tcp_target: Option<String>, // alvo efetivo após CLI/config
    pub udp_target: Option<String>, // None = probe não executado
    pub traceroute: Option<Vec<TracerouteHop>>,
    pub errors: Vec<PhaseError>,
    pub warnings: Vec<Warning>,
}

pub struct PhaseDiagnostics {
    pub method: MeasurementMethod,
    pub stats: Option<PhaseStats>,
    pub rcode: Option<DnsRcode>, // só DNS preenche; None nos demais ou quando as respostas divergem
    pub error: Option<PhaseError>,
}

pub enum DnsRcode {
    NoError,
    NxDomain,
    ServFail,
    Refused,
    Other(u16),
}

pub struct PhaseStats {
    pub n: u32,
    pub p50: Duration,
    pub p95: Duration,
}

pub struct DnsDiagnostics {
    pub a: Option<PhaseDiagnostics>,
    pub aaaa: Option<PhaseDiagnostics>,
    pub resolver: String,
    pub system_resolver: Option<String>,
    pub comparison: Option<ResolverComparison>,
}

pub struct ResolverComparison {
    pub configured: PhaseDiagnostics,
    pub system: PhaseDiagnostics,
    pub delta_p50: SignedMillis,
}

pub struct TlsDiagnostics {
    pub handshake: Option<Duration>,
    pub version: Option<String>,
    pub cipher_suite: Option<String>,
    pub alpn: Option<String>,
    pub certificate: Option<CertificateSummary>,
    pub error: Option<PhaseError>,
}

pub struct CertificateSummary {
    pub subject: String,
    pub issuer: String,
    pub not_before: time::OffsetDateTime,
    pub not_after: time::OffsetDateTime,
    pub days_remaining: i64,
}

pub struct TracerouteHop {
    pub ttl: u8,
    pub addr: Option<std::net::IpAddr>,
    pub rtts: Vec<Duration>,
    pub rtt_median: Option<Duration>,
    pub sent: u8,
    pub received: u8,
    pub loss: Option<Percent>,
}

pub struct TrafficReport {
    pub app: AppTrafficReport,
    pub pcap: Option<PcapTrafficReport>,
}

pub struct AppTrafficReport {
    pub payload_bytes: ByteCount,
    pub header_bytes: Option<ByteCount>, // Some só se todas as fases com payload forem HTTP/1.1; None em HTTP/2/3 ou mistura
    pub by_phase: Vec<PhaseTraffic>,
    pub by_stream: Vec<StreamTraffic>,
    pub stalls: u32,
    pub burstiness: Option<Cv>, // None com menos de 2 amostras de 100ms
    pub overhead_ratio: Option<OverheadRatio>, // (payload+header)/payload; Some só com payload > 0 e header_bytes Some
}

pub struct PhaseTraffic {
    pub phase: Phase,
    pub payload_bytes: ByteCount,
    pub header_bytes: Option<ByteCount>, // HTTP/1.1; None em HTTP/2/3
}

pub struct StreamTraffic {
    pub stream: StreamId,
    pub payload_bytes: ByteCount,
    pub header_bytes: Option<ByteCount>, // HTTP/1.1; None em HTTP/2/3
}

pub struct PcapTrafficReport {
    pub wire_bytes: ByteCount,
    pub packets: u64,
    pub retransmits: u32,
    pub out_of_order: u32,
    pub duplicate_acks: u32,
    pub rtt: Option<Duration>,
    pub overhead_ratio: Option<OverheadRatio>, // None com payload zero, wire_bytes = 0 ou captura incompleta (wire < payload)
}

pub enum Direction { Download, Upload }

pub struct ThroughputSample {
    pub at: Duration,
    pub phase: Phase,
    pub direction: Direction,
    pub stream: Option<StreamId>, // None = agregada
    pub bits_per_second: BitsPerSecond,
}

pub struct LatencySample {
    pub at: Duration,
    pub phase: Phase,
    pub method: MeasurementMethod,
    pub stream: Option<StreamId>, // None = agregada
    pub rtt: Duration,
}

pub struct SampleSeries {
    pub throughput: Vec<ThroughputSample>,
    pub latency: Vec<LatencySample>,
}

pub struct BenchPlanSummary {
    pub mode: TestMode,
    pub duration: Duration,
    pub warmup: Duration,
    pub download_bytes: Option<ByteCount>, // Some só no modo bytes
    pub upload_bytes: Option<ByteCount>,   // Some só no modo bytes
    pub request_bytes: ByteCount,
    pub sample_interval: Duration,
    pub max_download_bytes: Option<ByteCount>,
    pub max_upload_bytes: Option<ByteCount>,
}

pub struct BenchReport {
    pub schema_version: u16,
    pub started_at: time::OffsetDateTime,
    pub seed: u64,
    pub target: TargetSummary,
    pub plan: BenchPlanSummary,
    pub status: ReportStatus,
    pub runs: Vec<BenchRun>,
    pub summary: Vec<BenchSummary>,
}

pub struct BenchRun {
    pub test_id: TestId,
    pub protocol: ProtocolSelection,
    pub streams: u8,
    pub download: Option<DirectionReport>,
    pub upload: Option<DirectionReport>,
    pub status: ReportStatus,
    pub errors: Vec<PhaseError>,
    pub warnings: Vec<Warning>,
}

pub struct BenchSummary {
    pub protocol: ProtocolSelection,
    pub streams: u8,
    pub direction: Direction,
    pub n: u32,
    pub median: BitsPerSecond,
    pub iqr: BitsPerSecond,
    pub min: BitsPerSecond,
    pub max: BitsPerSecond,
    pub ci95: Option<Interval<BitsPerSecond>>,
    pub ci_reason: Option<String>,
    pub efficiency: Option<Efficiency>,
    pub efficiency_n: u32, // pares válidos usados; 0 sem pares
    pub plateau: Option<bool>, // None só com throughput(N) = 0; Some(false) sem pares
}

pub struct MonitorRecord {
    pub schema_version: u16,
    pub started_at: time::OffsetDateTime,
    pub target: TargetSummary,
    pub protocol: Option<ProtocolInfo>, // somente download; None se nada foi negociado
    pub probe: MonitorProbe,
    pub status: ReportStatus,
    pub metrics: MonitorMetrics,
    pub violations: Vec<ThresholdViolation>,
    pub errors: Vec<PhaseError>,
    pub warnings: Vec<Warning>,
}

pub struct MonitorProbe {
    pub duration: Duration,          // janela medida; sem warmup
    pub bytes: Option<ByteCount>,    // None = sem teto
    pub latency_samples: u32,
    pub sample_interval: Duration,
    pub streams: u8,                 // herdado de test.streams
    pub protocol: ProtocolSelection, // herdado de test.protocol
    pub request_bytes: ByteCount,    // herdado de test.request_bytes
}

pub struct MonitorMetrics {
    pub dns: Option<PhaseStats>,    // consulta efetivamente usada
    pub tcp: Option<PhaseStats>,    // connect ao host e à porta efetivos de download_url
    pub download: Option<DirectionReport>,
    pub latency: Option<LatencyStats>, // inclui loss e loss_ci do probe
}

pub enum ThresholdMetric { Download, LatencyP95, Loss }

pub struct ThresholdViolation {
    pub metric: ThresholdMetric,
    pub threshold: String,
    pub observed: String,
}
```

`Option` significa “não executado, não medido ou falhou”; zero nunca é usado como sentinela. `status` distingue `Partial`, `Failed` e `Cancelled`; a derivação está em 5.4. `Report.errors`/`warnings` cobrem throughput, latência e falhas do engine; `DiagnosticsReport.errors`/`warnings` cobrem só DNS, TCP, TLS, ICMP, UDP e traceroute, sem espelhamento entre os dois níveis. No `run`, o `DiagnosticsReport` aninhado copia `schema_version`, `started_at`, `target` e `status` do topo; no `diagnose`, ele é standalone. `TargetSpec.preset` é a chave aplicada (`cloudflare`, `custom` ou `None`); `TargetSpec.server` é só o rótulo humano (`"Cloudflare"` ou o host de `download_url`) e nunca decide URL, cap ou SNI. `Report` é serializável, versionado e independente de como foi produzido; a saída humana e a TUI são apenas renderizações desse tipo.

---

## 4. Protocolos e medições

### 4.1 Matriz de protocolos

| Protocolo | O que mede | Pré-requisito | Feature |
|---|---|---|---|
| ICMP echo | RTT, perda, jitter | DGRAM/raw; pode exigir admin conforme a política do Windows | padrão, com fallback |
| TCP connect | RTT de SYN, sucesso/recusa/timeout | nenhum | padrão |
| DNS | tempo de resolução, A/AAAA, erros | nenhum | padrão |
| TLS | handshake, versão, cifra, ALPN, certificado | nenhum | padrão |
| HTTP/1.1 | TTFB, download, upload | nenhum | padrão |
| HTTP/2 | multiplexação, TTFB, throughput | ALPN `h2` | `http2` (padrão) |
| HTTP/3 (QUIC) | handshake QUIC, TTFB, throughput | ALPN `h3` | `quic` |
| UDP echo | RTT, perda, jitter | endpoint que responda | `udp`, via `diagnose --udp-target` ou `diagnostics.udp = true` |
| Traceroute | caminho, RTT e perda por hop | socket raw | `traceroute`, via `diagnose` |
| Pcap | bytes no fio, retransmissões, overhead | Npcap/libpcap | `pcap` |

A matriz é uma combinação suportada, não um enum único: `ProtocolSelection` escolhe a versão HTTP; `ProtocolInfo` registra o transporte e a aplicação efetivamente negociados; `MeasurementMethod` acompanha as medições de latência. O modo `auto` escolhe o maior protocolo **implementado na build**, não apenas compilado: até T3.1 oferece só HTTP/1.1 e não anuncia `h2` no ALPN; `protocol = "http2"` explícito retorna `Unsupported`. Depois de T3.1, `auto` negocia `h2` e cai para HTTP/1.1. HTTP/3 nunca é ativado sem configuração explícita. O `run` mede apenas HTTP (`auto | http1 | http2 | http3`); TCP connect e UDP echo são probes do `diagnose`, porque precisam de endpoint próprio. Protocolo explícito sem a feature compilada (`http2` sem `http2`, `http3` sem `quic`) retorna exit 2 antes de qualquer socket, com a feature faltante na mensagem; `auto` nunca escolhe um protocolo não compilado. Latências de métodos diferentes não são comparadas entre si nem misturadas no mesmo agregado.

### 4.2 Metodologia de throughput

**Modo e terminação**

- Padrão: `mode=duration`, 4 streams, warmup de 1s, 10s de medição e amostras a cada 100ms. `duration` é a janela medida; o tempo total é `warmup + duration`.
- `mode=duration`: mede até `duration`; se o corpo da requisição terminar antes, a mesma stream abre outra requisição de `request_bytes` até completar a janela. `requests` e `reconnects` contam isso.
- `mode=bytes`: cada direção termina ao atingir `download_bytes`/`upload_bytes`, ou antes por `ServerEnded`, erro ou cancelamento. Os alvos são agregados por direção e incluem o warmup; cada stream para quando o orçamento global acaba. Cada requisição usa `min(request_bytes, restante)`. `duration` é o teto de segurança; se o alvo não for atingido, a terminação é `DurationElapsed`. Se `max_*_bytes` for atingido, a terminação é `ByteCapReached`. Alvo esgotado durante o warmup deixa a janela medida vazia e gera `ShortMeasurement`.
- O cap conta o warmup. Com 200 MB/100 MB e warmup de 1s, a janela de 10s esgota em ~145/73 Mbps; entre o cap e 2× o cap a janela encurta mas continua válida. `ShortMeasurement` só aparece com `effective_duration < 5s`, ou seja, acima de ~267 Mbps download / ~133 Mbps upload.
- Host público (`speed.cloudflare.com`) fica limitado a 200 MB/100 MB por default e recusa acima de 2 GB/1 GB; host custom pode omitir `max_*_bytes` (sem cap) ou usar valor alto, permitindo medir links de 2,5 Gbps+.
- `effective_duration < 5s` gera `ShortMeasurement`; não emite grau de bufferbloat nem IC de throughput. Entre 5s e 10s, a janela é válida mas mais curta que o pedido.
- Erros de um stream não abortam os demais; cada stream carrega `termination` e `error`. Um probe que falha depois de medir retorna `Ok` com `termination = Error` e o parcial preservado; `Err(ProbeError)` só quando nada foi medido e o engine sintetiza a stream zerada.
- Terminação da direção: precedência fixa `Cancelled` > `ByteCapReached` > `ByteTargetReached` > `DurationElapsed` (qualquer stream chegou ao deadline) > `Error` (qualquer stream falhou) > `ServerEnded` (todas terminaram por fim de servidor). Uma stream que chegou ao deadline mantém a direção em `DurationElapsed`, mesmo que outra tenha falhado.
- `DirectionReport.effective_duration` é o wall-clock da janela medida: do início da primeira stream medida até a última stream ativa parar (deadline, orçamento ou erro). `StreamReport.effective_duration` é o first-to-last byte da própria stream; as taxas da direção são `soma dos contadores / wall-clock`, nunca a soma das taxas por stream, e o gate de `ShortMeasurement` usa o wall-clock da direção.
- Fase de throughput só conta como medida com `bytes.payload > 0` e `effective_duration > 0`; fase de latência, só com `received > 0`. `ServerEnded` com zero bytes é fase inválida, gera o warning `EmptyPayload` e a limitação `EmptyBody`; sem outra fase crítica válida, o status é `Failed`.
- Não há retry durante a medição. Reconexão só é usada para continuar a janela no modo duração, e é contada.

**Taxas em camadas**

- `effective_duration = 0` não divide: `payload_goodput = 0`, `transport_payload = 0` e `application = None`; a terminação da direção continua a da precedência acima (stream sintetizada → `Error`; warmup esgotado → `ByteTargetReached`/`ByteCapReached`).
- `payload_goodput`: bytes úteis do corpo divididos por `effective_duration`.
- `application`: payload + cabeçalhos e framing; medido em HTTP/1.1 e `None` em HTTP/2 e HTTP/3, porque o HPACK não permite atribuir bytes por requisição com confiança. No agregado da direção, `TransferRates.application` só é `Some` quando toda stream com `bytes.payload > 0` tem o contador; stream com payload zero é ignorada e não bloqueia o `Some`, e se nenhuma stream tem payload positivo a taxa é `None`. As taxas por stream preservam o parcial.
- `transport_payload`: bytes que cruzam a fronteira do socket via `CountingIo`, incluindo TLS e framing; em UDP/QUIC é o payload do datagrama. Por construção, `transport_payload >= application` quando `application` é `Some`.
- `wire`: não existe por direção; o pcap é run-level e registra `PcapTrafficReport.wire_bytes` e `overhead_ratio` da execução completa. Nunca é inferido nem rateado por direção.
- Totais vêm de contadores atômicos e do outcome, não da soma das amostras de 100ms. Amostras descartadas afetam a UI e a variabilidade, não o total.

**Agregação**

- `steady_state` = mediana das janelas de 1s após o warmup; `peak` = maior janela de 1s; `ramp_up` = tempo até 90% do steady-state, e é `None` quando `steady_state` é `None` ou zero. Sem pelo menos um bloco completo de 1s, `steady_state`, `peak` e `variability` são `None`; `rates` e os totais continuam válidos.
- `fairness` = índice de Jain entre streams; `None` se o total for zero.
- `variability` traz `n`, min/max, p10/p90, CV e descartes quando há bloco completo.
- IC95 de throughput por block bootstrap de blocos de 1s, com seed fixa; só com pelo menos 3 blocos completos e amostras suficientes. Blocos incompletos são descartados e contados. Caso contrário, `ci95: None` e `ci_reason`.

**Backpressure e upload**

- Upload envia chunks fixos de 64 KiB com no máximo 4 chunks em voo; o corpo nunca é alocado inteiro.
- Canais de amostras são limitados; `try_send` descarta e incrementa o contador, sem bloquear o I/O.
- O resultado é client-observed; `server_confirmed_bytes` só é preenchido se o servidor informar. No agregado da direção, só é `Some` quando **todas** as streams têm confirmação; qualquer stream sem confirmação deixa o total `None`, nunca soma parcial.
- Não há tuning de `SO_SNDBUF`/`SO_RCVBUF`; controle de congestionamento é do SO/QUIC e apenas registrado.

### 4.3 Latência, jitter e perda

- Latência idle: ICMP a 10 Hz por uma janela de `min(3s, duration)` (30 amostras no caso normal, proporcionalmente menos se `duration < 3s`), antes do warmup e sem consumir `duration`. O alvo é o `latency_target` (por padrão o host de `download_url`; o fallback TCP usa a porta efetiva do alvo, que é a porta declarada ou, se omitida, a de `download_url`); se o socket ICMP for negado, o método vira TCP connect. O método efetivo fica em `LatencyStats.method`.
- O `surge-ping` tenta socket `DGRAM` primeiro e cai para `RAW` se o `DGRAM` falhar; não há pré-checagem de elevação. Em Windows sem permissão para `RAW`, o resultado é fallback TCP, com `IcmpUnavailable` e `IcmpFallback`.
- Latência sob carga: os mesmos probes rodam a 10 Hz na janela medida, no mesmo alvo, durante download e upload; o relatório separa `loaded_down` e `loaded_up`. Para bufferbloat, idle e loaded usam o mesmo método, alvo e porta.
- ICMP mede RTT de rede; TCP connect mede RTT de SYN; TLS mede handshake; QUIC mede handshake; TTFB mede tempo de aplicação. Métodos diferentes não são comparados nem somados no mesmo agregado; se a comparação for inevitável, o relatório emite `MixedMethods`.
- `p50`, `p95` e `p99` são calculados sobre RTTs válidos, com `n`, min/max. O IC95 usa bootstrap de 1.000 reamostragens com seed fixa; sem IC quando `n < 30`, com `ci95: None` e `ci_reason`.
- Perda tem IC de Wilson (`loss_ci`) quando `sent >= 30`; abaixo disso, `loss_ci: None` e `loss_ci_reason`. `LatencyCi` cobre apenas p50/p95/p99.
- Jitter: `d_i = |rtt_i - rtt_{i-1}|` e `jitter_mad = median(d_i)`. Só emparelha RTTs consecutivos cujo intervalo entre envios seja no máximo 1,5 × a cadência; um timeout quebra a cadeia e o próximo RTT inicia novo par. Precisa de pelo menos 2 RTTs válidos; RTT constante produz zero; sem dados, `None`.
- Perda: `(sent - received) / sent`, somente para métodos com request/response explícito (ICMP e UDP echo). TCP connect, TLS, HTTP e handshake QUIC não medem perda de pacotes e retornam `None`. Timeout conta como perdido; zero só é emitido quando `sent > 0` e todos responderam.
- Se ICMP for negado, o método vira `TcpConnect`, `loss` fica `None` e o relatório adiciona a limitação `IcmpUnavailable` e o warning `IcmpFallback`; nunca se reporta perda de pacotes baseada em TCP.

### 4.4 Bufferbloat

Compara a mesma série de latência em idle e sob carga, medida no mesmo alvo e porta. O alvo padrão (`"auto"`) é o host e a porta efetivos de `download_url`, para que o bufferbloat reflita o caminho saturado. O relatório traz p50/p95/p99 de cada lado e os deltas; o grau usa o delta do p95:

| Grau | Delta do p95 |
|---|---:|
| A | ≤ 5 ms |
| B | ≤ 30 ms |
| C | ≤ 60 ms |
| D | ≤ 200 ms |
| F | > 200 ms |

- Quando `idle` e `loaded` existem, `delta_p50/p95/p99 = loaded - idle`; com qualquer lado ausente, os três deltas são `None`, nunca zero.
- `tail_warning = loaded.p99 > 2 * loaded.p95 && loaded.p99 > 100ms`; é `false` quando `loaded` é `None`.
- `saturated_for` é o tempo em que o throughput instantâneo ficou em pelo menos 80% do steady-state; `load_fraction = min(observado / steady_state, 1.0)`. Ambos são `Some` só quando `steady_state > 0` e há amostras suficientes; caso contrário, `None`.
- Só emite grau quando: `steady_state = Some(s)` com `s > 0`, `idle` e `loaded` presentes, `idle.n >= 10`, `loaded.n >= 30`, duração efetiva >= 5s, `saturated_for >= 5s` com `load_fraction >= 0.80`, mesmo método nas duas séries e nenhuma limitação severa (rate limit, 5xx, truncamento, medição curta, cap atingido).
- Se algum gate falhar, `grade: None` e `status: Inconclusive`, com o motivo em `notes`; os campos derivados que não puderam ser calculados ficam `None`. Uma direção tentada mas sem insumos suficientes vira `Some(BufferbloatDirection { status: Inconclusive, ... })`; só a direção não tentada é `None` em `BufferbloatReport`. Não se inventa grau com dados insuficientes.
- Suspeita de teto do servidor vira confiança baixa e `ServerLimitSuspected`; nunca uma afirmação de que o link está saturado.
- Download e upload são avaliados separadamente. A regra é heurística e documentada em `docs/metodologia.md`.

### 4.5 DNS, TCP, TLS e TTFB

- DNS: 10 consultas sem cache, A e AAAA separados em `DnsDiagnostics.a` e `.aaaa`, com p50/p95 e `rcode` (`NoError`/`NxDomain`/`ServFail`/`Refused`/`Other`). O probe retorna `DnsOutcome { series, rcode }`: NXDOMAIN/SERVFAIL/REFUSED são `Ok` com `rcode`, não erro; `rcode` é `Some` quando todas as respostas daquela família têm o mesmo código, `None` só quando os códigos divergem, e nesse caso o `DiagnosticsReport` emite `DnsInconsistentRcode`; se todas as tentativas expirarem, o retorno é `Err(ProbeError::Timeout { phase: Phase::ResolveDns })`, nunca `Ok` com `rcode: None`; no relatório, `PhaseError.kind` é `ErrorKind::Timeout`. O engine copia `series` para `PhaseDiagnostics.stats` e `rcode` para `PhaseDiagnostics.rcode`. `resolver` traz o endereço configurado; com `diagnostics.dns_compare = true`, `system_resolver` e `comparison` comparam o resolver do sistema com o configurado e registram `delta_p50`.
- TCP: tempo de `connect` e resultado (sucesso, recusa, timeout), em `PhaseDiagnostics.stats`.
- UDP echo: RTT, jitter e perda por request/response; roda só com `diagnostics.udp = true` (default `false`) e `udp_target` preenchido, ou com `--udp-target` na execução. Presença de `udp_target` sem `udp = true` não liga o probe.
- TLS: tempo de handshake, versão negociada, cifra, ALPN e resumo do certificado (subject, issuer, validade, dias restantes). O resumo é extraído do DER com `x509-parser`; o `rustls` sozinho só expõe o certificado bruto. Verificação fica ligada por padrão; `--insecure` é flag global, só desliga a verificação com aviso explícito e nunca é default. Falha total de TLS deixa `handshake`, `version` e `cipher_suite` como `null` e preenche `TlsDiagnostics.error`; sucesso parcial mantém os campos medidos e o erro. O SNI efetivo é registrado em `TargetSummary.sni` e enviado no handshake apenas quando há hostname HTTPS; URL em IP não envia SNI. Ele não muda o host usado para verificar o certificado. O TLS do `diagnose` usa o host e a porta efetivos de `download_url` **somente quando o esquema é `https`**; com `http://`, `tls` fica `None` e o relatório emite o warning `TlsSkipped` em vez de abrir TLS na porta 80. `tcp_target` e `udp_target` não abrem TLS.
- TTFB: tempo entre o envio da requisição e o primeiro byte da resposta, por stream. Cada `StreamReport.ttfb` traz `n`, p50 e p95; upload e requisições sem primeiro byte ficam `None`. O `DiagnosticsReport.ttfb` agregado alimenta o waterfall do `diagnose`.
- Traceroute: 3 probes por TTL; cada `TracerouteHop` traz `rtts` (até 3, na ordem dos probes), `rtt_median`, `sent`, `received` e `loss`, além de `ttl` e `addr`. O alvo é o **host** de `latency_target`, sem porta (o `latency_target` pode ser `host:port`); `--tcp-target` não altera o traceroute. Exige a feature `traceroute` e pode exigir Administrador; um `--traceroute-target` independente fica fora do v1.
- O relatório de diagnóstico monta um waterfall: DNS → TCP → TLS → TTFB. `DiagnosticsReport` não inclui `traffic`: análise de tráfego pertence ao `run`, que satura o link. `diagnostics.pcap = true` só vale para `run`; no `diagnose`, é ignorado com warning. `tcp_target` e `udp_target` registram os alvos efetivos; ambos ficam `None` quando o probe correspondente não rodou. `udp` é `Option<LatencyStats>`: falha total deixa `None` e o motivo em `errors[]`; falha parcial aparece em `n`, `loss` e `loss_ci`.

### 4.6 Análise de tráfego

**Padrão (`AppAnalyzer`):**

- Bytes de payload e de cabeçalhos por fase e por stream, materializados em `by_phase: Vec<PhaseTraffic>` e `by_stream: Vec<StreamTraffic>`. O warmup aparece só em `by_phase` (`DownloadWarmup`/`UploadWarmup`) e entra em `payload_bytes`; `by_stream` cobre apenas as fases medidas, porque `StreamTraffic.stream` não é opcional. `traffic.app` é run-level e inclui o warmup; os totais de `DirectionReport` e a linha humana de tráfego cobrem só a janela medida.
- Detecção de stalls (intervalos > 500ms sem bytes); stalls, burstiness, `payload_bytes` e `header_bytes` são run-level e incluem o warmup. `burstiness` é `Option<Cv>`: `None` com menos de 2 amostras de 100ms.
- Overhead e bytes de cabeçalho só em HTTP/1.1; em HTTP/2/3 ficam `None`, porque o HPACK não permite atribuição por stream. `AppTrafficReport.header_bytes` é `Some` só se `payload_bytes > 0` e toda fase com payload positivo for HTTP/1.1 com header medido; mistura de protocolos ou qualquer fase sem header resulta em `None`, enquanto `by_phase`/`by_stream` preservam o header individual. `overhead_ratio = (payload_bytes + header_bytes) / payload_bytes` (= `1 + header/payload`), sempre ≥ 1.0, só existe com `payload_bytes > 0` e `header_bytes: Some`; `header_bytes` agrega as mesmas fases de `payload_bytes`, incluindo o warmup. Com payload zero é `None`, mesmo com cabeçalho reportado.
- Comparação entre payload, aplicação e transporte; `wire` só no pcap run-level.

**Opcional (`PcapAnalyzer`, feature `pcap`):**

- Captura somente metadados, com `snaplen` pequeno e filtro BPF restrito ao fluxo de teste.
- Conta bytes no fio, pacotes, retransmissões TCP, pacotes fora de ordem, ACKs duplicados e RTT.
- Calcula overhead real = bytes no fio / bytes de payload. `TrafficReport.pcap` é `Some` só quando a captura produziu pacotes; `overhead_ratio` é `Some` só com `payload_bytes > 0`, `wire_bytes > 0` e `wire_bytes >= payload_bytes`; captura incompleta (`wire_bytes < payload_bytes`) deixa `None` e gera a limitação `PcapIncomplete`. O bloco cobre a execução completa, incluindo o warmup.
- Nunca grava payload nem conteúdo de aplicação.
- Exige Npcap (Windows) ou libpcap (Linux/macOS); a interface pode ser explícita ou detectada.
- O parser é testado com pacotes sintéticos; o teste de captura real é `#[ignore]`.

### 4.7 Qualidade e limitações do servidor

`QualityReport` responde “este número representa o link?”. Ele não transforma suspeita em veredito.

**Sinais observados:**

- 429/503 com `Retry-After`; 5xx persistente (duas ou mais respostas); reset e corpo truncado.
- TTFB maior que `max(5 × RTT, 100ms)`; platô ao dobrar streams no `bench` (ganho < 20%).
- Headers de cache/CDN (`Age`, `CF-Cache-Status`, `X-Cache`) e `Content-Encoding` fora do conjunto esperado (`identity`, `gzip`, `br` ou `zstd`, case-insensitive); só valor de header desconhecido gera `UnexpectedEncoding`, e coding suportado não vira limitação. Esses valores vêm de `StreamReport.signals: Option<ResponseSignals>`: `age`, `cache_status` normalizado e `content_encoding` da primeira resposta de cada stream; `None` quando a stream não recebeu resposta. `CacheCdn` e `UnexpectedEncoding` são derivados de `signals`, nunca de headers lidos fora do probe.
- Falha ao decodificar o corpo com um coding suportado não é sinal de servidor: vira `ErrorKind::Decode` em `ThroughputOutcome.error`/`StreamReport.error`, com `termination = Error` e bytes já recebidos preservados, sem novo exit code. `UnexpectedEncoding` continua restrito ao valor desconhecido do header.
- Carga insuficiente (`load_fraction < 0.80`); medição curta (`effective_duration < 5s`); cap atingido. Assimetria download/upload é normal em link residencial e não reduz a confiança por si só.
- Poucas amostras (`n < 30`), métodos diferentes, amostras descartadas, ICMP ou pcap indisponível.

**Classificação:**

- `Confidence::High`: nenhum sinal relevante, amostras suficientes e mesma metodologia.
- `Confidence::Medium`: um sinal moderado ou dados parciais que ainda permitem concluir.
- `Confidence::Low`: rate limit, 5xx persistente, truncamento, medição curta, platô com suspeita de servidor ou poucas amostras.

Cada sinal vira `Limitation { kind, severity, detail }`, com texto “possível limitação do servidor”. A curva de streams do `bench` é o que confirma ou descarta a suspeita; comparação entre servidores fica fora do v1. Sem essa evidência, o relatório não afirma qual lado é o gargalo.

---

## 5. CLI e TUI

### 5.1 Comandos

| Comando | Função |
|---|---|
| `netscope run` | Teste completo pontual (padrão) |
| `netscope diagnose` | Diagnóstico sem saturar o link |
| `netscope monitor` | Probes periódicos + JSONL + thresholds |
| `netscope bench` | Comparação de protocolos e streams com N execuções |
| `netscope config validate` | Valida e mostra erros com caminho do campo |
| `netscope config show` | Mostra a configuração resolvida em TOML |
| `netscope completion <shell>` | Gera completions via `clap_complete` |

**Flags globais:** `--config <path>`, `--log-level`, `--no-color`, `--quiet`, `--insecure`, `--server <preset>`, `--ipv4`, `--ipv6`. `--quiet` suprime a saída humana e o progresso em stderr; não altera `--json`, que continua sendo o único conteúdo de stdout. `--ipv4`/`--ipv6` valem para `run`, `diagnose`, `monitor` e `bench`, são mutuamente exclusivos e sobrescrevem `general.ip_family`; sem nenhum dos dois vale o campo (default `auto`).

**Flags de `run`:** `--json`, `--tui`, `--samples`, `--protocol`, `--mode`, `--streams`, `--duration`, `--download-bytes`, `--upload-bytes`, `--max-download-bytes`, `--max-upload-bytes`, `--pcap`.

**Flags de `diagnose`:** `--json`, `--tcp-target <host:port>`, `--udp-target <host:port>`, `--traceroute`. A lista descreve o estado final da CLI; `--udp-target` e a feature `udp` entram em T3.3/M3, então em M2 o binário expõe só `--tcp-target`.

**Flags de `monitor`:** `--count <N>`, `--fail-fast`, `--json` (JSONL), `--history <path>`.

**Flags de `bench`:** `--runs`, `--protocols`, `--streams`, `--format table|json|csv`, `--seed`.

`--json` e `--tui` são mutuamente exclusivos; combinar os dois é erro de uso com exit 2. `--tui` em saída não-TTY falha com exit 2 e mensagem clara; sem a feature `tui`, a flag informa como recompilar e também retorna exit 2. `--insecure` é global, só afeta comandos que abrem TLS (`run`, `diagnose`, `bench`, `monitor`), imprime aviso em stderr e nunca é default. `--protocol` em `run` aceita apenas `auto | http1 | http2 | http3`; `http2` sem a feature `http2` ou `http3` sem `quic` falha com exit 2 antes de qualquer socket. TCP/UDP são probes do `diagnose`. `--udp-target` liga o probe UDP só naquela execução. `--pcap` pertence apenas ao `run`; no `diagnose`, `diagnostics.pcap = true` é ignorado com warning. `--ipv4` e `--ipv6` são mutuamente exclusivos; sem nenhuma das duas, a família é `auto` (dual-stack/Happy Eyeballs, ordem do resolver).

`--server` é flag global (vale para `run`, `diagnose`, `monitor` e `bench`) e um atalho de preset aplicado **depois** do TOML e **antes** da validação: `--server cloudflare` substitui `download_url`, `upload_url` e `latency_target` e injeta o SNI do preset **quando `server.sni` não estiver definido**; como os caps são por host resolvido, os limites públicos de 200 MB/100 MB passam a valer. `--server custom` exige URLs explícitas no TOML, não injeta SNI e preserva um `sni` explícito; a derivação automática do host só ocorre em `https://` com hostname (URL em IP ou `http://` fica sem SNI); preset desconhecido retorna exit 2. Se o SNI efetivo divergir do host de `download_url`, o comando avisa em stderr (`SniMismatch`). No v1, `download_url` e `upload_url` precisam ter o mesmo host e o mesmo esquema.

Features opcionais: `--pcap`, `--traceroute` e `--udp-target` exigem a feature correspondente. Numa build sem a feature, a flag explícita falha com exit 2 e a mensagem “recompile com a feature X”. Se a capacidade vier só do config (`diagnostics.pcap = true`, `traceroute = true` ou `udp = true`), o comando avisa e segue sem o probe, para não quebrar config compartilhada entre builds. No `bench`, protocolo cuja feature não está compilada (`http3` sem `quic`, `http2` sem `http2`) falha com exit 2 **antes da primeira execução**, listando as combinações impossíveis, a feature faltante e o campo `bench.protocols`; o `bench` nunca pula uma combinação em silêncio. O default de `bench.protocols` já nasce válido para a build (`["http1"]` mais `"http2"` quando a feature existe), então `bench` sem flags funciona também em `--no-default-features`; `http3` nunca é default.

### 5.2 Exemplo de saída humana

```text
netscope 0.1.0 — Cloudflare
Protocolo: HTTP/1.1 · Transporte: TCP · Streams: 4 · Modo: duração (10s)

Download   payload 94.3 Mbps · app 96.8 Mbps · transporte 98.1 Mbps
           steady 96.1 · pico 101.2 · ramp-up 1.8s · IC95 91.2–97.4
Upload     payload 41.7 Mbps · app 42.9 Mbps · transporte 43.6 Mbps
           steady 42.0 · pico 44.1 · ramp-up 2.1s
Latência   idle (ICMP) p50 12.4 / p95 18.1 / p99 27.3 ms · n=30
           sob carga down (ICMP) p95 41.2 ms · n=100
           sob carga up (ICMP) p95 46.8 ms · n=100
Jitter     idle (ICMP) MAD 1.8 ms · perda 0.0% (ICMP)
DNS        8.2 ms p50 / 14.1 ms p95
TCP        18.4 ms · TLS 31.2 ms · TTFB 42.8 ms
Bufferbloat download Grau B (+23.1 ms no p95; p99 +38.4 ms) · upload Grau A (+4.2 ms)
Qualidade  alta · sem limitações relevantes
Tráfego    (janela medida, download+upload) payload 170.0 MB · app 174.6 MB · transporte 177.1 MB
Fairness   download Jain 0.97 · upload Jain 0.98
```

Nas linhas de taxa, `app —` aparece quando `application` é `None` (HTTP/2/3); a coluna nunca é omitida nem recebe valor inventado. `wire` não existe por direção: com pcap, o bloco `Fio (pcap, execução)` mostra `wire_bytes` e `overhead_ratio` da execução completa, incluindo warmup.

### 5.3 JSON

- `schema_version: 1`, sem ANSI, com todos os campos do relatório.
- `--samples` adiciona `samples` ao `Report`, com as séries de throughput e latência; por padrão o campo é `null` para manter o JSON pequeno. A flag existe só no `run`: `diagnose` e `bench` emitem agregados (`PhaseStats`, `BenchRun`) e não têm séries temporais.
- `target.download_url` guarda o template configurado, com ou sem `{bytes}`; `target.download_url_resolved` guarda a URL da primeira requisição, já substituída quando havia `{bytes}`. O template é estável para comparar execuções e reproduzir a config; o resolvido prova o que foi realmente pedido. `target.preset` é a chave aplicada (`cloudflare`, `custom` ou `null`) e `target.server` é só o rótulo humano, nunca usado para URL, cap ou SNI. No `diagnose`, que não pede payload, `download_url_resolved` é `null`; o `run` e o `monitor` o preenchem. No `bench`, é a URL da primeira requisição de download do primeiro run que baixou algo, na ordem dos runs, e `null` se nenhum run chegou a baixar (falha de preflight). O `target` continua plano no JSON (`TargetSpec` achatado).
- `protocol` é `null` quando nenhum probe negociou; quando existe, traz transporte, aplicação e controle de congestionamento, sem método. O método de cada série fica em `latency`/`diagnostics`.
- Latência traz `sent` e `n` (respostas recebidas); `loss` e `loss_ci` derivam deles, e timeout não vira amostra.
- Números sempre finitos; campos indisponíveis são `null`. `status` indica `complete`, `partial`, `failed` ou `cancelled`.
- `errors[]` traz fase, stream opcional, tipo e mensagem; `warnings[]` traz código e mensagem. No topo ficam os erros de throughput, latência e engine; os do `DiagnosticsReport` aninhado ficam só nele, sem espelhamento. Cada `StreamReport` traz `signals` (`age`, `cache_status`, `content_encoding`) ou `null` sem resposta.
- As três taxas por direção aparecem em `rates` (`payload_goodput`, `application`, `transport_payload`); `wire_bytes` e `overhead_ratio` ficam só em `traffic.pcap`, run-level. `quality` sempre existe; `bufferbloat.*.grade` é `null` quando o resultado é inconclusivo. Os totais de `traffic.app` incluem o warmup; `throughput.*` e a linha humana de tráfego cobrem só a janela medida.
- `diagnose --json` usa `DiagnosticsReport` (com `schema_version`, `started_at`, `target`, `status`, `errors`, `warnings`, DNS detalhado com `rcode`, UDP como `LatencyStats` opcional, `tcp_target`/`udp_target` efetivos e TLS com campos opcionais), sem `traffic`; falha total deixa as métricas da fase nulas e preenche `error`. `bench --format json` usa `BenchReport { schema_version, started_at, seed, target, plan, status, runs[], summary[] }` e `monitor` grava um `MonitorRecord` por linha JSONL (incluindo `probe { duration, bytes, latency_samples, sample_interval, streams, protocol, request_bytes }`), todos com `schema_version: 1`.
- Logs vão para stderr; stdout contém apenas o JSON, permitindo pipe para `jq`.

### 5.4 Códigos de saída

| Código | Significado |
|---:|---|
| 0 | Sucesso completo |
| 1 | Erro interno ou de I/O não classificado |
| 2 | Configuração, uso ou feature inválida |
| 3 | Falha de rede em todas as fases críticas |
| 4 | Threshold de monitoramento violado |
| 5 | Resultado parcial: algumas fases falharam, mas há dados úteis |
| 130 | Interrompido por `Ctrl-C` |

`Partial` não é falha total: o código 5 permite que scripts detectem o resultado incompleto sem descartar o JSON. Confiança baixa, sozinha, não muda o exit code; só `status = partial` gera 5. No `monitor`, a violação de threshold (4) prevalece sobre o parcial. Se o probe inteiro falhar (todas as fases críticas), o código é 3; se nenhuma métrica válida permitir avaliar thresholds, não há 4 — só 3 ou 5, conforme o resultado.

**Derivação de `ReportStatus`** (cada comando define suas fases críticas):

- `Cancelled`: o token de cancelamento disparou; exit 130, mesmo com dados parciais.
- `Failed`: nenhuma fase crítica produziu medição válida; exit 3.
- `Partial`: ao menos uma fase crítica tem dado válido, mas houve erro em fase crítica ou stream com `termination = Error`; exit 5.
- `Complete`: caso contrário; exit 0.

Fases críticas por comando:

- `run`: latência idle e download; upload quando o plano o inclui. DNS/TCP/TLS são precondições do throughput. `DurationElapsed` normal e `ServerEnded` com bytes > 0 são `Complete`; `ServerEnded` com zero bytes é fase inválida (`EmptyPayload`), vira `Failed` quando não sobra fase crítica válida e não é parcial por si só.
- `diagnose`: só as fases habilitadas depois de config+flags — DNS com `dns`, TCP com `tcp_connect`, TLS quando `download_url` é `https` e `tls`, TTFB com `ttfb`, ICMP com `icmp`. Fase desligada não roda e não é crítica; `TlsSkipped` cobre só `http://`. Se nenhum probe crítico (DNS/TCP/TLS/TTFB/ICMP) ficar habilitado, o comando falha na validação com exit 2, mesmo com UDP/traceroute ligados. UDP e traceroute são opcionais: falham como warning e nunca geram `Partial`.
- `monitor`: latência idle e download do probe. Threshold violado (4) prevalece sobre `Partial` (5); `Failed` continua 3.
- `bench`: cada run usa a regra do `run`. `BenchReport.status` é `Cancelled` se o token disparou (exit 130); senão `Failed` se nenhum run teve dado válido, `Partial` se algum run não ficou completo, `Complete` se todos ficaram. Exit 0 **só** com todos os runs `Complete`; 5 se ao menos um run é válido e algum não está completo; 3 se nenhum é válido; 130 cancelado; 2 erro de config ou feature.

`DiagnosticsReport` aninhado no `run` não tem precedência própria: seu `status` é o do `Report` que o contém. Quando emitido sozinho (`diagnose`), segue a regra acima.

`RunError::Unsupported` → exit 2; `RunError::Io`/`Internal` → exit 1. Cancelamento não é `RunError`: vira `Report.status = Cancelled` e exit 130.

### 5.5 TUI

- Feature `tui`, ligada por padrão; `--no-default-features` gera binário somente CLI.
- Layout: cabeçalho (servidor, protocolo, tempo), medidores de download/upload, sparkline de throughput, painel de latência, waterfall de fases, tabela de streams e rodapé de teclas.
- Teclas: `q` sair, `p` pausar, `r` reiniciar, `d` diagnóstico, `Tab` alternar painéis, `?` ajuda.
- Atualização por snapshot a 10 Hz; renderização a 20–30 fps.
- Guarda de terminal restaura o modo texto em saída normal, `Ctrl-C` e panic.

---

## 6. Configuração TOML

### 6.1 Exemplo completo

```toml
[general]
timeout = "5s"
log_level = "info"
output = "human"          # human | json
color = "auto"            # auto | always | never
ip_family = "auto"        # auto | ipv4 | ipv6 (auto = dual-stack/Happy Eyeballs)

[server]
preset = "cloudflare"     # cloudflare | custom
download_url = "https://speed.cloudflare.com/__down?bytes={bytes}"
upload_url = "https://speed.cloudflare.com/__up"
latency_target = "auto"   # auto = host e porta efetivos de download_url
dns_server = "1.1.1.1:53"
# sni = "speed.cloudflare.com" # opcional; default = host de download_url

[test]
mode = "duration"          # duration | bytes
protocol = "auto"         # auto | http1 | http2 | http3
streams = 4
duration = "10s"
warmup = "1s"
request_bytes = "25MB"    # tamanho de cada requisição e {bytes} do preset
download_bytes = "25MB"   # alvo apenas no modo bytes
upload_bytes = "10MB"     # alvo apenas no modo bytes
sample_interval = "100ms"
# max_download_bytes = "200MB" # opcional; default 200MB em host público, sem cap em host custom
# max_upload_bytes = "100MB"   # opcional; default 100MB em host público, sem cap em host custom

[diagnostics]
dns = true
icmp = true
tcp_connect = true
tls = true
ttfb = true
bufferbloat = true
traceroute = false
pcap = false              # vale só para run; ignorado com warning no diagnose
dns_compare = false
tcp_target = "speed.cloudflare.com:443" # opcional; default = host e porta efetivos de download_url
udp = false               # liga o probe UDP; exige udp_target
# udp_target = "echo.exemplo.net:7"      # endpoint de echo; obrigatório se udp = true

[monitor]
interval = "5m"
count = 0                 # 0 = infinito
history = "netscope-history.jsonl"
probe_duration = "3s"     # janela medida do probe de download
probe_bytes = "100MB"     # teto; use "none" para desligar (custo alto em links rápidos)
latency_samples = 30      # 3s a 10 Hz
min_download = "50Mbps"
max_latency = "50ms"
max_loss = "1%"

[bench]
runs = 10                 # IC95 exige n >= 10; runs menores deixam ci95 = null
protocols = ["http1", "http2"] # exemplo explícito; omitir usa default da build (http1 + http2 se houver feature)
streams = [1, 2, 4, 8]
```

### 6.2 Precedência e validação

1. Flags da CLI.
2. Arquivo indicado por `--config`.
3. `netscope.toml` no diretório atual.
4. Configuração padrão compilada.

- `25MB` = 25.000.000 bytes; `25MiB` = 26.214.400 bytes. A diferença é documentada.
- Durações usam `humantime`; tamanhos e bitrates têm `Deserialize` próprio.
- `mode=duration` ignora `download_bytes`/`upload_bytes`; `request_bytes` é validado entre 1 MB e 1 GB.
- `mode=bytes` exige alvos maiores que zero e menores ou iguais a `max_download_bytes`/`max_upload_bytes`; os alvos incluem o warmup e, se ele esgotar o alvo, a janela medida fica vazia.
- `warmup` é validado entre 0s e metade de `duration` nos dois modos; `warmup = 0` é válido. O erro aponta `test.warmup`, o valor informado e o limite `duration / 2`; no modo `bytes`, a mensagem lembra que `duration` é o teto de segurança.
- `request_bytes` é validado entre 1 MB e 1 GB mesmo quando `download_url` não tem `{bytes}`; nesse caso a URL é usada como está.
- `sample_interval` entre 100ms e 1s, menor ou igual a `duration` (e a `probe_duration` no monitor); fora disso é erro de config.
- `latency_target`, `diagnostics.tcp_target`, `diagnostics.udp_target` e `diagnostics.dns_server` são validados por um parser único `host[:porta]` (IPv6 entre colchetes, sem esquema/caminho/credenciais, porta 1–65535); `latency_target` aceita `auto`, `tcp_target` herda a porta efetiva, `udp_target` exige porta e `dns_server` usa 53 por default. Sintaxe inválida é exit 2 antes de socket; resolução/conexão falha em runtime continua erro de fase.
- `monitor.interval` deve ser maior que zero (default `5m`); `monitor.count >= 0`; `bench.runs >= 1` (default 10). `bench.runs < 10` é válido, mas produz `ci95: None`.
- `monitor` herda `test.streams`, `test.protocol` e `test.request_bytes`; esses valores ficam registrados em `MonitorProbe` e não têm campo próprio em `[monitor]` no v1.
- `general.ip_family` aceita `auto`, `ipv4` ou `ipv6`; as flags `--ipv4`/`--ipv6` são mutuamente exclusivas e sobrescrevem o campo.
- Caps são política por host resolvido: `speed.cloudflare.com` usa 200 MB/100 MB por padrão e recusa acima de 2 GB/1 GB; host custom aceita `max_*_bytes` opcional, e a ausência significa sem cap.
- `latency_target = "auto"` resolve para o host e a porta efetivos de `download_url`; um alvo explícito tem o host usado como está e, sem porta, herda essa porta efetiva, e 443 é só o default de `https` sem porta; a regra “alvo explícito não é reescrito” vale para esse campo, não para `--server`, que é uma sobrescrita operacional explícita de `download_url`/`upload_url`/`latency_target`.
- `server.preset = "custom"` exige `download_url` e `upload_url` explícitas; preset desconhecido é erro. `--server`, flag global, é aplicado depois do TOML e antes da validação, substituindo o pacote do preset. `download_url` e `upload_url` precisam ter o mesmo host **e o mesmo esquema** (case-insensitive; portas podem diferir), senão o erro aponta `server.upload_url`; um único SNI cobre as duas direções.
- `server.sni` é `Option<String>`; o efetivo é `sni` explícito → SNI do preset `cloudflare` → host de `download_url`, mas a derivação automática só vale para `https://` com hostname. Com `http://` ou host IP, o efetivo é `None`; HTTPS por IP verifica o IP/SAN sem SNI. SNI explícito com `download_url` em `http://` ou em host IP é erro de validação (exit 2), validado depois de preset/`--server` e antes de sockets. `custom` não injeta SNI nem apaga valor explícito. SNI explícito inválido (esquema, porta ou IP) é erro; divergência com o host da URL gera warning `SniMismatch`.
- `bench.protocols` é lista não vazia de `http1`/`http2`/`http3`, sem duplicatas; `bench.streams` é cadeia de dobramento (estritamente crescente, cada valor = 2 × anterior, 1–64, sem duplicatas); `run --streams` aceita um único valor. O default é resolvido pelas features compiladas: `["http1"]` mais `"http2"` quando `http2` existe; `http3` só entra explicitamente. `bench.runs` default 10; valores menores são válidos, mas produzem `ci95: None` com motivo. Lista explícita continua validada estritamente, inclusive contra features ausentes.
- `diagnostics.udp` default `false`; `udp = true` exige `udp_target` preenchido; `--udp-target` liga o probe só na execução. `diagnostics.pcap = true` é aceito só no `run`; no `diagnose`, é ignorado com warning.
- `monitor.probe_duration` fica entre 1s e 60s; `monitor.probe_bytes` é `Option<ByteCount>`: ausente usa `100MB`, `"none"`/`"unlimited"` desliga o teto, zero é inválido; `monitor.latency_samples >= 10` (default 30); quando `Some`, o probe termina no primeiro de duração/bytes; `min_download` é avaliado com `effective_duration >= 0,5s`, inclusive com cap; `monitor.min_download`, `max_latency` e `max_loss` são opcionais.
- Campos desconhecidos falham; campos omitidos usam defaults; valores explícitos nunca são ajustados silenciosamente. O default de `bench.protocols` é resolvido na CLI com as features compiladas; `config show` imprime a lista efetiva.
- `config show` imprime a configuração resolvida e validada, não o arquivo bruto.

---

## 7. Monitoramento e benchmarks

### 7.1 `monitor`

- Executa um plano leve a cada intervalo: DNS + TCP + ICMP + latência idle com `latency_samples` probes (default 30, 3s a 10 Hz) **antes** do download; depois, download por `probe_duration` (default 3s) com teto opcional `probe_bytes` (default 100 MB; `"none"` desliga). Usa `test.streams`, `test.protocol`, `test.request_bytes` e `test.sample_interval`; esses valores ficam em `MonitorProbe`. Protocolo explícito sem a feature compilada (`http2`/`http3`) falha com exit 2 antes do primeiro probe, igual ao `run`. O monitor não mede latência sob carga nem faz warmup.
- O monitor **não tem warmup**: `probe_duration` é exatamente a janela medida do download; o warmup de 1s existe só no `run` (`test.warmup`). Com defaults, cada execução leva ~6–7s (DNS + TCP + 3s de latência idle + 3s de download), então o custo de ~1,2 GB/h com 100 MB a cada 5 min continua válido.
- Escreve um `MonitorRecord` JSONL por execução, com timestamp, alvo (`download_url_resolved` preenchido pelo download do probe), protocolo (`null` se nada negociou), `probe { duration, bytes, latency_samples, sample_interval, streams, protocol, request_bytes }`, métricas (`dns`/`tcp` como `PhaseStats` opcional, `download: Option<DirectionReport>`, `latency: Option<LatencyStats>`), violações de threshold, erros e versão do schema. `dns` é a consulta efetivamente usada pelo teste (uma série, sem o split A/AAAA do `diagnose`) e `tcp` é o connect ao host e à porta efetivos de `download_url` (443 em `https` sem porta, 80 em `http` sem porta); como cada fase roda uma vez, `n = 1` e `p50 = p95`. Falha total de cada fase fica `None`, com o motivo em `errors[]`. O `status` segue a derivação de 5.4, com latência e download como fases críticas.
- `--count N` limita a N execuções; `0` significa infinito até `Ctrl-C`.
- `--fail-fast` encerra na primeira violação de threshold; sem ele, apenas registra e continua.
- Thresholds só são avaliados com métrica válida: `min_download` exige `download = Some`, `termination != Error | Cancelled` e `effective_duration >= 0,5s` (inclusive com cap); `max_latency` exige `latency = Some` e `n >= 10`; `max_loss` exige `loss = Some`. Métrica ausente ou insuficiente gera warning (`FewSamples`, `MixedMethods`, `IcmpFallback` etc.) e o threshold é ignorado — nunca vira violação nem exit 4.
- `min_download` compara `payload_goodput` na janela de `probe_duration`; janela curta gera warning. `max_latency` compara o p95 da latência idle. `max_loss` compara a perda do probe de latência (ICMP); se o ICMP for negado e o método cair para TCP, `loss = None` e o threshold é ignorado. Não há `min_upload` no v1, porque o monitor só mede download.
- Exit code: 3 se o probe inteiro falhar, 5 se for parcial sem violação, 4 se qualquer threshold válido for violado (4 prevalece sobre 5). `violations` contém apenas violações reais; thresholds ignorados ficam em `warnings`.
- Exit code 4 ao final se qualquer threshold foi violado, mesmo sem `--fail-fast`; `--fail-fast` só antecipa a saída. `Ctrl-C` retorna 130.
- O histórico é append-only; rotação/compactação fica fora do v1 e pode ser feita por ferramentas externas.

### 7.2 `bench`

- Matriz de protocolos × streams × execuções, sempre contra um único servidor no v1.
- `bench.protocols` ou `--protocols http1,http2`; `bench.streams = [1, 2, 4, 8]` ou `--streams 1,2,4,8`; a lista é uma cadeia de dobramento: estritamente crescente, cada valor = 2 × anterior, entre 1 e 64. Cada execução usa uma quantidade fixa; lista de um elemento gera `efficiency: None`. Omitir `protocols` usa o default da build (`http1` e, se a feature existir, `http2`); `http3` só entra explicitamente.
- O `run` mantém `--streams N` fixo; para varredura de streams, use `bench`.
- Ordem das execuções é intercalada e determinística com `--seed`, para reduzir viés de cache/térmico.
- Cada execução usa o mesmo plano, exceto protocolo e quantidade de streams. Esse plano comum fica em `BenchReport.plan` (`BenchPlanSummary`: mode, duration, warmup, `download_bytes`/`upload_bytes` no modo bytes, request_bytes, sample_interval e caps), para reproduzir o bench a partir do JSON.
- Resultado por direção e combinação: mediana, IQR, mínimo, máximo e `n`; IC95 com `n >= 10`, senão `None` com `ci_reason`. `bench.runs` default 10; `--runs 5` é válido, mas deixa `ci95: None`. Cada `BenchRun` carrega `status`, `errors` e `warnings` do run, para que a falha fique registrada sem contaminar a mediana. Com 10 runs × protocolos × streams, o custo passa de 10 minutos e é documentado.
- Eficiência só entre pares consecutivos da cadeia, pareando runs por índice de repetição, direção e protocolo; usam-se só pares com ambas as medições válidas (`payload > 0` e duração > 0). `efficiency = mediana(t(2N) / t(N)) / 2`, e `efficiency_n` é o número de pares usados. `ganho = mediana(t(2N) / t(N)) - 1`; `plateau` é `Some(true)` quando o ganho é menor que 20%, `Some(false)` caso contrário ou quando não há pares, e `None` só quando `throughput(N) == 0`. Sem pares: `efficiency = None`, `efficiency_n = 0`, `plateau = Some(false)`. Isso é evidência de limite do servidor, do cliente ou do link, não um veredito automático.
- Saída em tabela, JSON ou CSV. `--format json` emite `BenchReport { schema_version, started_at, seed, target, plan, status, runs[], summary[] }`, com cada run reutilizando `DirectionReport` e `test_id`; `target.download_url_resolved` vem do primeiro run que baixou algo, na ordem dos runs, e fica `null` se nenhum baixou. `--format csv` emite uma linha por run × direção, com cabeçalho fixo `run,protocol,streams,direction,status,payload_bytes,warmup_bytes,application_bytes,transport_bytes,effective_duration_ms,payload_bps,application_bps,transport_bps,steady_bps,peak_bps,requests,reconnects,termination,errors,warnings`; nulos viram campo vazio, decimal com ponto, ordem run→download/upload e UTF-8 sem BOM. `errors`/`warnings` usam `code: message` unidos por `;` e aspas RFC 4180 quando necessário; run que falha antes de qualquer direção emite uma única linha com `direction` e métricas vazias e o motivo em `errors`. A tabela tem uma linha por `summary` (`protocol, streams, direction, n, median, IQR, ci95, efficiency, efficiency_n, plateau`, com `—` quando `None`) e uma seção separada com os runs não completos.
- `summary` tem uma linha por direção (`download`/`upload`) e combinação **somente quando `n >= 1`**; combinações que falharam ficam em `runs[]` com `status`, `errors` e `warnings`, e não geram mediana. Eficiência/platô são calculados por direção. Com `throughput(N) == 0`, `efficiency` e `plateau` são `None` e `efficiency_n = 0`; sem pares válidos mas com `throughput(N) > 0`, `efficiency = None`, `efficiency_n = 0` e `plateau = Some(false)`; com pares, `plateau = Some(ganho < 20%)`.
- Exit code do `bench`: 0 só com todos os runs `Complete`; 5 quando ao menos um run tem dado válido e ao menos um não está completo (inclusive Complete + Failed); 3 quando nenhum run tem dado válido; 2 para config inválida ou protocolo sem feature; 130 quando `BenchReport.status = Cancelled`, que tem precedência. `BenchReport.status` acompanha essa derivação.
- Protocolo sem a feature compilada aborta o `bench` com exit 2 antes da primeira execução, listando `bench.protocols` e a feature faltante; pular a combinação produziria uma matriz incompleta que parece comparação válida.
- O `bench` reutiliza o `Engine`; não existe caminho de medição paralelo.

### 7.3 Benchmarks de código

- `criterion` para percentis (1k/10k/100k amostras), parse/validação de config, serialização JSON, agregação de tráfego e throughput loopback.
- `Throughput::Bytes` nos benchmarks de I/O local.
- CI apenas compila os benchmarks; execução é manual ou nightly.
- Resultados não são gate de CI; regressões são investigadas com `critcmp`.

---

## 8. Estratégia de testes

### 8.1 Unitários

| Área | Casos |
|---|---|
| Unidades | conversão bits/bytes, parsing de `25MB` vs `25MiB`, formatação, overflow, validação de `OverheadRatio`/`Efficiency`/`SignedMillis` |
| Config | defaults, precedência, campo desconhecido, ranges, modo duração/bytes, alvos agregados por direção, `warmup` 0..=duration/2 nos dois modos, `warmup` acima do limite = exit 2 e `warmup = 0` válido, `warmup_bytes`, caps por host, `ip_family`, `--ipv4`/`--ipv6` globais, `bench.streams` em cadeia, `bench.runs`, default de `bench.protocols` por feature, `dns_compare`, `udp`/`udp_target`, `probe_bytes = "none"`, `preset = "custom"` exige URLs, `--server` substitui o pacote do preset, SNI efetivo (explícito → preset → host), derivado só em HTTPS hostname (URL em IP/`http://` sem SNI), SNI explícito com `http://` ou IP = exit 2, warning `SniMismatch`, host único entre `download_url`/`upload_url`, herança de porta do `latency_target` (443 em `https`, 80 em `http`, porta custom) e preservação de porta declarada, mesmo esquema entre download/upload, `{bytes}` opcional, alvos do modo bytes incluindo warmup, parser `host[:porta]` de `latency_target`/`tcp_target`/`udp_target`/`dns_server`, `monitor.interval > 0`, `bench.runs >= 1` e `sample_interval` entre 100 ms e 1 s |
| Estatística | percentis, jitter MAD (timeout quebra a cadeia de pares), perda `Option`, Jain, ramp-up, IC bootstrap, IC de Wilson para perda, variabilidade, amostras insuficientes |
| Fases | transições válidas/inválidas, `TerminationReason`, cancelamento, resultado parcial, derivação de `ReportStatus`/exit code (`Error` + `DurationElapsed` = `Partial`; `ServerEnded` com bytes > 0 = `Complete`; `ServerEnded` com zero bytes = fase inválida e `EmptyPayload`; todas as fases críticas falharem = `Failed`) |
| Relatório | round-trip JSON, `schema_version`, `Option` vira `null`, três taxas por direção + `wire_bytes` run-level no pcap, totais `application_bytes`/`transport_bytes` fechando com os streams, `quality`, `samples` com `--samples`, `DiagnosticsReport` completo com `tcp_target`/`udp_target` e `PhaseDiagnostics.rcode`, `PhaseStats` opcional, `StreamReport.ttfb`, `StreamReport.signals` (`age`/`cache_status`/`content_encoding`) copiado de `ThroughputOutcome.signals`, `MonitorRecord.probe`/`metrics.dns`/`metrics.tcp`, `download_url_resolved`, `BenchReport.plan`/`status`/`BenchRun.errors`/`efficiency_n`, ownership de `errors`/`warnings` sem espelhamento, `TargetSpec.preset` como chave aplicada e `server` como rótulo humano, `TargetSpec` achatado, `protocol` por direção e top-level com ordem download→upload, `sent`/`n` em latência, ausência de `NaN`/`Inf` |
| Protocolos | separação transporte/aplicação, método em `LatencyStats`/`PhaseDiagnostics`, `ProtocolSelection` na intenção e `negotiated` no outcome, métodos mistos, perda `None` fora de ICMP/UDP, parse X.509 de subject/issuer/validade, DNS A/AAAA com `rcode` para NXDOMAIN/SERVFAIL, traceroute `rtts`/`rtt_median`, UDP só com probe habilitado e como `LatencyStats`, `tcp_target`/`udp_target` `None` quando o probe não rodou, TLS do diagnose só em `https` com `TlsSkipped` em `http://` |
| Qualidade | 429/503 + `Retry-After`, 5xx, truncamento, TTFB lento, platô, cap, confiança baixa |
| CLI | conflito `--json`/`--tui`, TUI sem feature ou em não-TTY = exit 2, exit codes (incluindo 3, 4 e 5), parsing de flags, `--insecure` global, `--ipv4`/`--ipv6` globais, `--pcap` só no `run`, `--udp-target` por execução, `bench --format`, `bench` sem flags em build sem `http2` usa só `http1`, feature ausente com flag explícita = exit 2 e config-only = warning, threshold sem métrica não vira violação, combinação do `bench` sem feature = exit 2 antes da primeira execução, alvo com sintaxe inválida = exit 2 |

### 8.2 Integração

Servidores locais em `127.0.0.1:0`, sem portas fixas e sem internet:

- **HTTP (axum):** bytes fixos, chunked, primeiro byte lento, stall, 500, 429 com `Retry-After`, 503, redirect, headers grandes, conexão fechada, corpo truncado e corpo que termina antes da duração.
- **Upload:** streaming em chunks de 64 KiB, janela em voo, backpressure e corpo grande sem alocação total.
- **Duração/bytes:** modo duração repete requisições; modo bytes para no alvo agregado da direção, que inclui o warmup; cap conta warmup e gera `ByteCapReached`; alvo esgotado no warmup gera `ShortMeasurement`; duração efetiva curta gera `ShortMeasurement`.
- **Erro parcial de stream:** probe que mede e depois falha retorna `Ok` com `termination = Error` e `error`, mantendo bytes/TTFB; falha de decode de corpo suportado usa `ErrorKind::Decode`, não `UnexpectedEncoding`, e preserva os bytes; `Err(ProbeError)` só quando nada foi medido e a stream sintetizada fica zerada com `negotiated: None`; `server_confirmed_bytes` da direção é `Some` só quando todas as streams confirmam, senão `None`.
- **Orçamento de bytes:** `reserve` concorrente entre 64 streams nunca entrega além do cap; `refund` de corpo curto devolve o grant e outra stream aproveita; no modo bytes o warmup consome alvo e cap e o orçamento medido desconta os dois; no modo duração o warmup consome só o cap; cap e alvo zerados ao mesmo tempo terminam em `ByteCapReached`; alvo esgotado no warmup deixa a janela vazia.
- **Duração zero e corpo vazio:** janela medida vazia produz `effective_duration = 0`, taxas zeradas (`application = None`, sem `NaN`/`Inf`) e terminação herdada da precedência; `ServerEnded` com zero bytes gera `EmptyPayload`/`EmptyBody` e `Failed` quando nenhuma fase crítica válida resta, enquanto `ServerEnded` com bytes > 0 continua `Complete`.
- **Totais por camada:** `DirectionReport.application_bytes`/`transport_bytes` fecham com a soma das streams; `application_bytes` é `None` quando alguma stream com payload não mediu; a linha humana de tráfego lê os contadores e rotula download+upload.
- **Duração da direção:** `effective_duration` é o wall-clock entre o início da primeira stream e a parada da última ativa; throughput da direção é soma de contadores / wall-clock; `ramp_up` é `None` com `steady_state` `None`/0 e `overhead_ratio` é `None` com payload zero.
- **Caps por host:** host público aplica 200 MB/100 MB e recusa acima de 2 GB/1 GB; host custom sem `max_*_bytes` não tem cap.
- **TLS (rcgen + tokio-rustls):** handshake, certificado, ALPN, versão; com `download_url` em `http://`, o diagnose não abre TLS e emite `TlsSkipped`; o resumo X.509 é extraído do DER com `x509-parser`.
- **TCP:** connect, recusa, timeout; `diagnose --tcp-target`.
- **UDP echo:** eco, perda simulada, jitter; `diagnose --udp-target`.
- **DNS (hickory):** resposta A/AAAA separadas, NXDOMAIN/SERVFAIL retornam `Ok` com `rcode`; timeout total retorna `Err`, sem `rcode`; códigos divergentes entre as 10 consultas da mesma família retornam `Ok` com `rcode: None` e geram `DnsInconsistentRcode` no `DiagnosticsReport`; comparação opcional com o resolver do sistema.
- **QUIC (quinn):** handshake e stream, sob feature `quic`.
- **Orquestração:** execução completa contra a stack local, cancelamento, timeout, falha parcial de stream e classificação de qualidade; stream que falha antes de DNS/TCP/TLS/ALPN mantém `negotiated: None` sem derrubar as demais.
- **Outcome e contadores:** `TransferBytes` separa payload/aplicação/transporte; `signals` de `ThroughputOutcome` alimenta `StreamReport.signals` e fica `None` sem resposta; `requests`/`reconnects` chegam ao `DirectionReport` e excluem o warmup; `ttfb` por stream; `LatencySeries.sent`/`received` fecham com `n` e perda, e timeout não entra na série; direção com HTTP/1.1 e HTTP/2/3 mistos fica com `rates.application: None`; `Some` só quando toda stream com `payload > 0` mediu aplicação; qualquer stream positiva com `application: None` derruba a direção para `None`, e direção sem stream com payload positivo também é `None`; os valores parciais por stream são preservados.
- **Tráfego de aplicação:** `by_phase`/`by_stream` sempre trazem payload; o warmup aparece só em `by_phase` e em `payload_bytes`/`header_bytes`, nunca em `by_stream`; `header_bytes` agregado é `Some` só quando toda fase com payload positivo é HTTP/1.1 com cabeçalho medido, e fica `None` em HTTP/2/3 ou em mistura de versões; `by_phase`/`by_stream` preservam o header individual; `overhead_ratio = (payload+header)/payload` com payload > 0 e `header_bytes: Some`, e é `None` com payload zero ou sem cabeçalho.
- **Pcap:** backend falso com pacotes sintéticos; captura real não roda no CI; `run --pcap` registra `wire_bytes` e falha isolada; captura incompleta (`wire_bytes < payload_bytes`) deixa `overhead_ratio: None` e gera `PcapIncomplete`.
- **CLI (`assert_cmd`):** config inválida, JSON parseável, `--tui` em não-TTY = exit 2, `--json` + `--tui` = exit 2, exit 5 em resultado parcial, exit 4 em threshold de monitor, `bench --streams` e `bench --format json`; `--ipv4`/`--ipv6` valem em `run`/`diagnose`/`monitor`/`bench` e sobrescrevem `general.ip_family`; alvo com sintaxe inválida retorna 2 antes de abrir socket; `run --protocol http2/http3` sem feature retorna 2 antes da rede; `bench` sem `protocols` em build sem `http2` usa só `http1`; `--pcap`/`--traceroute`/`--udp-target` sem feature retornam 2, enquanto a mesma capacidade vinda do config apenas avisa; `--server cloudflare` sobrepõe URLs customizadas do TOML e `--server custom` sem URLs falha; `monitor --json`/`--history` e `--quiet` são aceitos; `bench --format csv` emite o cabeçalho, a ordem, os totais, `errors`/`warnings` e a linha de falha de preflight definidos em 7.2.
- **Monitor/bench:** `monitor --count 2` gera dois `MonitorRecord` com latência idle antes do download e objeto `probe { duration, bytes, latency_samples, sample_interval, streams, protocol, request_bytes }`; `download_url_resolved` é preenchido e `status` segue 5.4; protocolo explícito sem feature falha com exit 2 antes do primeiro probe; `bench` emite `plan` comum com alvos de bytes, `download_url_resolved` do primeiro run que baixou e CSV com cabeçalho fixo; `probe_bytes` aceita `Some` ou `"none"`; `min_download` é avaliado com cap quando `effective_duration >= 0,5s` e vira warning em janela curta; threshold sem métrica válida fica em `warnings`, sem `violations` e sem exit 4; probe totalmente falho retorna 3 e parcial sem violação retorna 5; `bench.runs = 10` gera `ci95`, `--runs 5` gera `null` com motivo; `bench` emite `BenchReport` com `status`, `seed`, `target`, runs com `errors`/`warnings` e summary por direção, sem linha para combinação com `n = 0`; `throughput(N) = 0` deixa `efficiency` e `plateau` `null`; sem pares válidos, `efficiency = None`, `efficiency_n = 0` e `plateau = Some(false)`; a eficiência usa a mediana das razões `t(2N)/t(N)` de runs pareados; o `monitor` não faz warmup e `probe_duration` é a janela medida; `MonitorRecord.protocol` reflete só o download, ou `null` se ele não negociou.
- **TUI (`TestBackend`):** snapshots de layout, teclas, taxas, qualidade e estados de erro.

Testes que exigem rede real usam `#[ignore = "requires internet"]` e `NETSCOPE_LIVE=1`; rodam manualmente, com payload pequeno.

### 8.3 Property-based (`proptest`)

- Config: `raw -> validada -> serialize -> parse -> validada` é idempotente; modo bytes exige alvo agregado <= cap; host público nunca aceita cap acima do máximo; host custom sem cap é válido; entrada inválida nunca entra em panic.
- Percentis: `p(0) = min`, `p(100) = max`, monotônicos em `p`, dentro de `[min, max]`.
- Jitter: `None` com menos de 2 RTTs; caso contrário ≥ 0; RTT constante resulta em 0.
- Perda: `Option`; ICMP/UDP com enviados = recebidos resulta em 0; TCP/TLS/HTTP resulta em `None`; nunca fora de `[0, 100]`; `loss_ci` só existe com `sent >= 30`.
- Jain: em `[1/n, 1]`; streams iguais resultam em 1.
- Agregação: soma de bytes / duração = throughput dentro de epsilon.
- Taxas: `payload <= application <= transport` quando `application` é `Some`; `wire` não existe por direção (`wire_bytes`/`overhead_ratio` ficam no pcap run-level); duração zero nunca produz `NaN`/`Inf`, e `overhead_ratio` é `None` com payload zero.
- Amostras: `phase` sempre pertence à fase da direção; `ThroughputSample` e `LatencySample` nunca misturam idle com loaded.
- Bench: `Efficiency >= 0`; `summary` só tem linhas com `n >= 1`, uma por direção/combinação; `ci95` segue o gate de `n >= 10`; `streams` é cadeia de dobramento; `runs` baixo produz `ci95: None` com motivo; `throughput(N) = 0` resulta em `efficiency: None` e `plateau: None`; sem pares válidos, `efficiency = None`, `efficiency_n = 0` e `plateau = Some(false)`; a eficiência é a mediana das razões `t(2N)/t(N)` dos pares; `BenchReport.status` segue a agregação dos runs.
- Diagnóstico: `udp` só é `Some` quando o probe rodou; `tcp_target`/`udp_target` são `None` se o probe não rodou e `Some` quando rodou, inclusive com falha; DNS preenche `rcode` e timeout total é `Err(ProbeError::Timeout { phase: Phase::ResolveDns })`, com `PhaseError.kind = ErrorKind::Timeout` no relatório; códigos divergentes na mesma família deixam `rcode: None` e geram `DnsInconsistentRcode`; `StreamReport.ttfb` é `None` em upload.
- Monitor: `probe.bytes` faz round-trip entre `None` e `"none"`; `probe.duration`, `latency_samples`, `sample_interval`, `streams`, `protocol` e `request_bytes` preservam os valores usados; `target.download_url_resolved` é preenchido pelo download.
- IC: bootstrap determinístico com seed; limites dentro da faixa observada; `n < 30` e menos de 3 blocos resultam em `None`.
- Wilson: resultado em `[0, 1]`, monotônico com sucessos e estreito com `n` maior.
- Status: `run`/`diagnose`/`monitor`/cada run do `bench` derivam `ReportStatus` das fases críticas do comando; `DurationElapsed` normal continua `Complete`, `ServerEnded` só é `Complete` com bytes > 0, o exit do `bench` é 0 só com todos os runs completos, e `DiagnosticsReport` aninhado copia o status do `Report`.
- Sinais: `ThroughputOutcome.signals` é copiado para `StreamReport.signals`; é `Some` quando houve resposta, com `age`/`cache_status`/`content_encoding`; `CacheCdn` e `UnexpectedEncoding` só aparecem a partir dele; corpo inválido com coding suportado gera `ErrorKind::Decode` e `termination = Error`, nunca `UnexpectedEncoding`.
- Terminação: `DurationElapsed`, `ByteTargetReached`, `ByteCapReached`, `ServerEnded`, `Error` e `Cancelled` são terminais; nenhuma transição sai deles.
- Latência: `received == samples.len()`, `n == received`, `loss` derivado de `sent`; `received = 0` vira falha de fase, nunca `loss = 100%`.
- Outcome: `payload <= application <= transport` quando `application` é `Some`; a soma dos streams fecha o total da fase; `sum(streams[].requests) == direction.requests` e o warmup não entra em `requests`/`reconnects`; `server_confirmed_bytes` só é `Some` quando todas as streams confirmam.
- Aplicação agregada: `rates.application` é `Some` somente se toda stream com `payload > 0` tem `application`; stream com `payload = 0` é ignorada e não bloqueia; qualquer stream positiva sem `application` resulta em `None`, e se nenhuma stream tem payload positivo a taxa é `None`.
- Protocolo por stream: `negotiated` é `None` quando a stream falha antes de negociar e a stream continua no relatório; `Report.protocol` segue download e depois upload, e `MonitorRecord.protocol` reflete só o download; ambos ficam `None` quando a direção correspondente não negociou.
- Terminação da direção: a precedência de 4.2 é total e determinística para qualquer combinação de terminações das streams.
- Tráfego de aplicação: `overhead_ratio.is_some() ⇒ header_bytes.is_some() && payload_bytes > 0`, e quando `Some` é igual a `(payload+header)/payload` e ≥ 1.0; `header_bytes` agregado só existe quando toda fase com payload positivo é HTTP/1.1 com cabeçalho medido, e fica `None` em HTTP/2/3 ou mistura; `by_phase`/`by_stream` preservam o header individual; `burstiness` é `None` com menos de 2 amostras; `traffic.app` inclui warmup e os totais de `DirectionReport` não; pcap incompleto (`wire_bytes < payload_bytes`) deixa `overhead_ratio: None` e gera `PcapIncomplete`.
- Orçamento: o saldo nunca fica negativo; a soma dos grants concedidos menos refunds é igual aos bytes transferidos; `Exhausted` só aparece com alvo ou cap zerado.
- Qualidade: rate limit, 5xx, truncamento, medição curta e platô reduzem a confiança; sem sinal e com amostras suficientes, a confiança é alta.
- Máquina de fases: nenhuma sequência de eventos sai de estado terminal ou entra em panic.
- JSON: round-trip preserva valores finitos, converte `None` em `null` e não produz `NaN`/`Inf`.
- URL: qualquer contagem válida gera URL `http(s)` sem credenciais.

Configuração: 256 casos por padrão; 1024 no CI quando `PROPTEST_CASES` estiver definido.

### 8.4 Benchmarks

Ver seção 7.3. Benchmarks de rede contra internet não entram no CI.

### 8.5 CI

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p netscope-cli --all-targets --features http2,tui,quic,udp -- -D warnings
cargo test --workspace
cargo test -p netscope-cli --features http2,tui,quic,udp
cargo build -p netscope-cli --no-default-features
cargo build -p netscope-cli --no-default-features --features quic
cargo test --doc --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny check
cargo llvm-cov --workspace --lcov --output-path lcov.info
```

As features só existem em `netscope-cli`/`netscope-net`; por isso o CI usa `-p` em vez de `--workspace --features`, que falha quando a feature não existe em todos os pacotes selecionados. O job `--no-default-features` e o build com uma feature isolada detectam forwarding quebrado.

Matriz:

- Ubuntu, Windows e macOS com Rust stable.
- A matriz de qualidade cobre o Rust stable nos três SOs; não há job separado de versão mínima.
- Job Linux separado com `libpcap-dev` para compilar `pcap,traceroute`.
- Windows e macOS compilam o build padrão sem `pcap`; o job Linux cobre a feature.
- Smoke real de pcap no Windows é manual, com Npcap instalado; não roda no CI.
- Cache de Cargo com `Swatinem/rust-cache`.
- `cargo test --no-default-features` para garantir o binário CLI-only.

### 8.6 Anti-flakiness

- Relógio monotônico para todas as medições.
- `tokio::time::pause` somente em lógica sem I/O real.
- Sem asserção de Mbps exato em socket real; validar bytes contados, invariantes e ordens de grandeza.
- Testes de IC/bootstrap usam amostras sintéticas e seed fixa; nunca dependem de wall clock.
- Não se afirma valor exato de IC; testa-se determinismo, limites e `None` quando faltam dados.
- Timeouts curtos e explícitos nos testes; nenhum teste pode pendurar.
- Testes de pcap/traceroute/ICMP usam backend falso; o smoke real é `#[ignore]`.
- Testes que compartilham recurso global usam `serial_test`.

---

## 9. Qualidade de código e documentação

### 9.1 Lints

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
unreachable_pub = "warn"
rust_2018_idioms = "warn"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
```

- `#![deny(missing_docs)]` nas crates de biblioteca.
- Testes podem usar `unwrap`/`expect`/`panic`: `#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]` no `lib.rs`/`main.rs` e o mesmo `allow` nos arquivos de `tests/`. O lint continua valendo para código de produção.
- `#[allow(clippy::...)]` só com justificativa em comentário, por exemplo conversão de `u64` para `f64` na estatística.
- `cargo clippy ... -- -D warnings` no CI.
- `rustfmt` estável; sem opções que exijam nightly.
- `cargo deny` para licenças, advisories e duplicatas.

### 9.2 Documentação pública

- Todo item público tem rustdoc; APIs fallíveis documentam erros; APIs que podem entrar em panic documentam quando.
- Idioma: saída humana, mensagens de erro, README e `docs/` em pt-BR; chaves JSON/TOML, identificadores, nomes de campos e mensagens de `--json`/JSONL em inglês.
- Exemplos de rustdoc compilam como doctests.
- `docs/arquitetura.md`: Tokio, task de agregação, `spawn_blocking`, thread pcap opcional, canais, ciclo de vida e diagrama.
- `docs/metodologia.md`: três taxas por direção (payload, aplicação, transporte) + wire run-level no pcap, jitter MAD, perda por método, IC/bootstrap, Wilson, Jain, ramp-up, gates de bufferbloat, amostragem do monitor/bench, DNS A/AAAA e limitações do servidor.
- `docs/configuracao.md`: todos os campos, tipos, defaults, ranges, modos duração/bytes, caps por host, `ip_family` e configuração do monitor.
- `docs/testes.md`: como rodar unitários, integração, proptest, benchmarks e live tests.
- `README.md`: instalação (incluindo Windows 10/11), requisitos de Npcap/Administrador, fallback de ICMP, limitações de proxy/CA corporativa, quick start, interpretação dos números, ética e uso responsável.

### 9.3 Segurança e privacidade

- TLS verificado por padrão, com trust store do usuário no Windows (`rustls-native-certs`) e fallback `webpki-roots`; CA instalada apenas em `LocalMachine` pode não ser carregada. `--insecure` é flag global, afeta só comandos que abrem TLS (`run`, `diagnose`, `bench`, `monitor`), imprime aviso em stderr e nunca é default.
- O SNI efetivo é registrado em `TargetSummary.sni`; o host de verificação do certificado continua sendo o host de `download_url`.
- URLs com credenciais são rejeitadas.
- Nenhum payload é gravado; pcap usa `snaplen` pequeno e apenas metadados.
- Captura pcap é opt-in; não há coleta de IP público, ASN ou metadados de rede no v1.
- Caps são política por host: `speed.cloudflare.com` usa 200 MB/100 MB e recusa acima de 2 GB/1 GB; host custom sem `max_*_bytes` não tem cap, por escolha explícita do usuário.
- Nenhuma telemetria; nenhum shell-out; nenhuma execução de comando externo.
- User-Agent identifica a ferramenta e a versão.

---

## 10. Roadmap e tarefas

### M0 — Fundação

| Tarefa | Arquivos | Entrega |
|---|---|---|
| T0.1 | `Cargo.toml`, `rust-toolchain.toml`, `.github/workflows/ci.yml` | Workspace, lints, CI, fmt, clippy, doc, manifesto de dependências da seção 2.5 e forwarding de features da CLI |
| T0.2 | `core/src/{units,error,report,sample}.rs` | Tipos fortes, erros, relatório serializável com `Option`, `TestMode`, `TerminationReason`, `samples` e os tipos de diagnóstico/bench/monitor |
| T0.3 | `core/src/config/*`, `cli/src/commands/{config,completion}.rs` | Config TOML validada, `config validate/show`, completions |

**Aceite:** `cargo test --workspace`, `cargo clippy ... -D warnings`, `cargo fmt --check` e `cargo doc` passam; config inválida aponta o campo e respeita modo/alvos/caps.

### M1 — Núcleo de medição

| Tarefa | Arquivos | Entrega |
|---|---|---|
| T1.1 | `core/src/stats.rs`, `core/src/aggregator.rs` | Task de agregação, percentis, jitter MAD, perda `Option`, Jain, ramp-up, variabilidade, bootstrap e Wilson |
| T1.2 | `core/src/{engine,phase,traits}.rs` | Orquestração, `TestMode`, `TerminationReason`, resultado parcial, cancelamento, mocks |
| T1.3 | `net/src/http/*`, `testkit` | HTTP/1.1 download/upload streaming, loop de requisições, `CountingIo`, três taxas, backpressure |
| T1.4 | `net/src/{dns,tcp,tls}.rs` | DNS, TCP, TLS e TTFB |
| T1.5 | `cli/src/commands/run.rs`, `cli/src/output/*` | `run` humano e JSON, incluindo taxas e resultado parcial |

**Aceite:** modo duração e modo bytes funcionam; alvo e cap geram terminações corretas; teste local mede bytes exatos; timeout, cancelamento e falha parcial de stream funcionam; JSON versionado parseável.

### M2 — Diagnóstico

| Tarefa | Arquivos | Entrega |
|---|---|---|
| T2.1 | `net/src/icmp.rs` | ICMP, fallback TCP, método por série, perda ICMP, capability detection |
| T2.2 | `core/src/stats.rs`, `core/src/report.rs` | Bufferbloat com p50/p95/p99, gates de validade e `Inconclusive` |
| T2.3 | `core/src/quality.rs`, `core/src/report.rs` | `QualityReport`, limitações, confiança e avisos |
| T2.4 | `net/src/traffic/app.rs` | Bytes, headers, stalls, burstiness, overhead |
| T2.5 | `cli/src/commands/diagnose.rs`, `cli/src/output/*`, `docs/metodologia.md` | Comando `diagnose` com `--tcp-target`, relatório completo e documentação |

**Aceite:** relatório completo contra stack local; ICMP negado por permissão degrada com aviso e método registrado, sem solicitar UAC; bufferbloat fica inconclusivo quando os gates falham; rate limit/truncamento reduzem a confiança.

### M3 — Protocolos e tráfego avançado

| Tarefa | Feature | Entrega |
|---|---|---|
| T3.1 | `http2` | HTTP/2 com ALPN e multiplexação |
| T3.2 | `quic` | QUIC/HTTP3 com quinn/h3 |
| T3.3 | `udp` | UDP echo com perda/jitter e `--udp-target` |
| T3.4 | `traceroute` | Traceroute com backend falso para testes |
| T3.5 | `pcap` | Captura de metadados, `wire_bytes` run-level, análise de retransmissões e flag `--pcap` no `run` |

Até T3.1, `protocol = "http2"` retorna `Unsupported` e `auto` não anuncia `h2` no ALPN; a feature `http2` já é default desde M0 apenas para não mudar o build padrão depois.

**Aceite:** cada feature compila isolada; testes locais passam; smoke real é `#[ignore]`; `wire_bytes`/`overhead_ratio` são run-level no pcap e ausentes sem ele.

### M4 — TUI

- `cli/src/tui/*`, feature `tui`.
- Dashboard com taxas em camadas, latência, bufferbloat, qualidade, teclas, snapshots e guarda de terminal.
- **Aceite:** `TestBackend` cobre estados; `--no-default-features` compila sem ratatui; `--tui` em não-TTY falha com mensagem clara, sem fallback silencioso.

### M5 — Monitor e bench

- `cli/src/commands/{monitor,bench}.rs`, `cli/src/store.rs`.
- JSONL append-only, thresholds, exit codes, matriz de protocolos × streams em um único servidor.
- **Aceite:** `monitor --count 2` gera 2 registros; threshold violado retorna 4 ao final, com ou sem `--fail-fast`, e `--fail-fast` apenas antecipa; `bench --format json` produz `BenchReport` com eficiência e platô por streams.

### M6 — Hardening e release

- Expansão de proptest (IC, Wilson, taxas, terminação), criterion, matriz CI, `docs/`, README, `deny.toml`; revisão final de idioma (pt-BR humano, inglês em chaves).
- Workflow de release com binários Windows/Linux/macOS; build Windows padrão sem Npcap/Administrador.
- **Aceite:** CI verde nos 3 SOs, docs sem warnings, benchmarks compilam, release assinado/versionado e build padrão Windows sem elevação.

---

## 11. Riscos e mitigação

| Risco | Impacto | Mitigação |
|---|---|---|
| Endpoint público muda ou limita taxa | Teste falha ou fica lento | URLs configuráveis, preset versionado, caps padrão, `QualityReport` com confiança baixa |
| Link mais rápido que o cap padrão | Teste de 10s encurta acima de ~145 Mbps (download) / ~73 Mbps (upload) e vira curto acima de ~267 Mbps / ~133 Mbps, com warmup de 1s | 200 MB/100 MB, com 1s de warmup, esgotam 10s em ~145/73 Mbps; entre o cap e 2× o cap a janela encurta mas é válida; `ShortMeasurement` só com `effective_duration < 5s`; host custom pode subir o cap ou omiti-lo |
| Host custom sem cap | Volume alto por escolha do usuário | Sem cap só fora do host público; a config exibe o valor efetivo e o volume medido |
| Alvo de latência em caminho diferente do throughput | Bufferbloat e latência não refletem o link saturado | `latency_target = "auto"` deriva do host de `download_url`; alvo explícito é documentado como outro caminho |
| SNI divergente do host da URL | TLS falha ou apresenta certificado de outro host | SNI efetivo = explícito → preset → host de `download_url` (só HTTPS com hostname); `custom` não injeta; SNI explícito com host IP ou `http://` é erro de validação (exit 2); divergência gera `SniMismatch` |
| `download_url` e `upload_url` em hosts diferentes | SNI único não cobre as duas direções | v1 exige o mesmo host (case-insensitive); erro em `server.upload_url` se diferirem; `download_sni`/`upload_sni` ficam para depois |
| Redirect HTTP para outro host | SNI e verificação foram calculados para a origem inicial | v1 não segue redirect cross-host; documentar como limitação e falhar com erro claro |
| ICMP pode exigir privilégio; pcap exige Npcap; traceroute pode exigir Administrador | Diagnóstico incompleto | Capability detection, fallback TCP, features opcionais, docs por SO; no Windows, o teste padrão não pede UAC |
| Ruído de timing | Números irreprodutíveis | Warmup, steady-state, mediana/p95, múltiplas amostras, IC com gates |
| Duração vs quantidade de bytes | Teste termina antes do esperado ou mede outra coisa | `TestMode` explícito, `effective_duration`, `TerminationReason`, `ShortMeasurement` |
| ICMP confundido com TCP/TLS/QUIC | Latência comparada de forma inválida | `MeasurementMethod` por série, sem mistura; `MixedMethods` quando inevitável |
| Servidor limita e parece link lento | Diagnóstico errado | `QualityReport`, sinais de rate limit/truncamento/platô, curva de streams do `bench` |
| Monitor consome volume alto | Uso inesperado de dados | `probe_bytes` default 100 MB como teto; `probe_duration` 3s; custo documentado (~1,2 GB/h no intervalo padrão); `probe_bytes = "none"` desliga o teto e o custo passa a ser explícito |
| `min_download` avaliado sobre probe cortado pelo cap | Falso negativo no monitor | Avaliado com `effective_duration >= 0,5s`, inclusive com cap; janela curta gera warning, não violação automática |
| `min_download` em janela de 0,5s | Ramp-up distorce a medida | Gate mínimo documentado; `probe_bytes = "none"` preserva `probe_duration`; usuário escolhe o trade-off |
| `--pcap` no `diagnose` | Coleta sem saturação e schema sem `traffic` | Flag existe só no `run`; `diagnostics.pcap` é ignorado com warning no `diagnose`; captura futura teria `--pcap-file` |
| Probe UDP ligado por acidente | Tráfego para endpoint errado | `diagnostics.udp = false` por default; `udp_target` sozinho não liga; `--udp-target` vale só na execução |
| Comparação de DNS adiciona consultas | Mais tráfego e tempo | `diagnostics.dns_compare` é opt-in; padrão só usa o resolver configurado |
| Traceroute com 3 probes por TTL | Diagnóstico mais lento | Limite de 3 probes, perda por hop e feature opt-in |
| IC/bootstrap com poucos dados | Falsa precisão | `n`, gates mínimos, `ci95: None` com motivo, `loss_ci` só com `sent >= 30`, amostras brutas durante a execução |
| QUIC/HTTP3 imaturo | Complexidade e bugs | Feature isolada, fase 3, testes locais com quinn |
| Pcap portátil (Npcap/libpcap) | Build/CI quebrado | Feature opcional, job Linux dedicado, parser testado com dados sintéticos; Windows sem Npcap no build padrão |
| CA não padrão no Windows (antivírus/proxy local) | TLS falha se a CA não estiver no store do usuário | `rustls-native-certs` + `webpki-roots`, erro claro e nota para instalar a CA no usuário; suporte corporativo fora do v1 |
| Firewall do Windows bloqueia o binário | Primeiro teste falha sem explicação | Detectar erro de conexão e documentar o prompt do Windows Defender Firewall |
| Escopo cresce | Mais superfície e manutenção | M0–M2 primeiro; não-objetivos explícitos; streams sweep só no `bench` |
| Backpressure e async | Deadlock, starvation ou perda de amostras | Canais limitados, task de agregação, `try_send` com contador, sem threads permanentes |
| Expectativa de controlar congestionamento | Usuário acha que a ferramenta ajusta a rede | Documentar que o controle é do SO/QUIC e apenas registrado |
| Dados sensíveis | Privacidade | Sem payload, pcap opt-in, sem telemetria e sem coleta de metadados públicos no v1 |

---

## 12. Decisões assumidas e pontos a confirmar

1. **Endpoint padrão:** preset Cloudflare + URLs customizadas. Alternativa: somente self-hosted, o que muda o escopo do MVP.
2. **Tráfego:** análise de aplicação por padrão e pcap opt-in. Alternativa: pcap obrigatório, exigindo Npcap/libpcap.
3. **TUI:** feature `tui` ligada por padrão; `--no-default-features` para CLI-only.
4. **Servidor próprio:** fora do v1; mocks locais apenas nos testes.
5. **Monitor:** JSONL local + thresholds; Prometheus/daemon fica para depois.
6. **Benchmarks:** criterion + subcomando `bench` com um servidor no v1; se quiser só criterion, o escopo diminui. Comparação entre servidores fica para depois.
7. **Modo padrão:** duração; modo bytes é opt-in. `duration` é a janela medida, sem contar `warmup`; alvos de bytes são agregados por direção; o cap conta o warmup (`warmup_bytes`). Host público usa 200 MB/100 MB e recusa acima de 2 GB/1 GB; host custom aceita `max_*_bytes` opcional e a ausência significa sem cap. `request_bytes` default de 25 MB; o usuário pode aumentar, mas não silenciosamente.
8. **Streams:** `run` usa quantidade fixa; a varredura de streams fica no `bench`. Alternativa: variar durante a medição, descartada por distorcer o resultado.
9. **Qualidade:** heurística com `Confidence` e limitações; sem veredito definitivo de gargalo. Alternativa: classificador automático, adiado.
10. **Arquitetura:** task de agregação + `spawn_blocking`; thread dedicada só para pcap. Alternativa: threads permanentes de estatística/store, descartada por complexidade e contenção.
11. **Windows para uso pessoal:** caminho padrão sem Administrador e sem Npcap; ICMP tenta primeiro e cai para TCP se negado; pcap/traceroute são opt-in. Não é produto corporativo.
12. **TLS no Windows:** `rustls-native-certs` (trust store do usuário) com fallback `webpki-roots`; CA instalada apenas em `LocalMachine` não é garantida; provider `ring` no v1.
13. **Dependências:** `tokio-stream` no lugar de `futures-util`; sem `crossbeam-channel`; `hdrhistogram` fora do MVP.
14. **TUI:** Windows Terminal; `--json` + `--tui`, `--tui` sem feature ou em console sem ANSI/TTY/UTF-8 falham com exit 2 e mensagem clara, sem fallback silencioso.
15. **Corporativo fora do v1:** sem proxy/PAC/NTLM/Kerberos, MSI/GPO ou suporte oficial a TI; CA de máquina é limitação documentada.
16. **Alvo de latência:** `auto` derivado do host de `download_url`, para medir o mesmo caminho do throughput; alvo explícito é permitido e rotulado.
17. **Idioma:** saída humana, erros e documentação em pt-BR; chaves JSON/TOML e identificadores em inglês.
18. **Metadados públicos:** IP público/ASN ficam fora do v1; nenhuma coleta externa além do teste contratado.
19. **`--server`:** aceita `cloudflare` ou `custom`. O flag é aplicado depois do TOML e antes da validação; em `cloudflare`, substitui `download_url`, `upload_url` e `latency_target` e injeta o SNI do preset quando `server.sni` não estiver definido. Em `custom`, exige `download_url`/`upload_url` explícitas no TOML, não injeta SNI e não inventa endpoint.
20. **Família de IP:** `general.ip_family = "auto"` usa dual-stack/Happy Eyeballs; `--ipv4`/`--ipv6` são flags globais de `run`/`diagnose`/`monitor`/`bench`, mutuamente exclusivas, e sobrescrevem o campo.
21. **Monitor:** mede só download, com latência idle antes da carga; `probe_duration` (3s) e teto opcional `probe_bytes` (100 MB; `"none"` desliga); `latency_samples` (30); sem `min_upload` no v1; `min_download` é avaliado com `effective_duration >= 0,5s`, inclusive com cap, e janela curta gera warning.
22. **Bench:** `summary` tem uma linha por direção e combinação apenas com `n >= 1`; IC95 com `n >= 10`; `runs` default 10 (5 é válido, mas sem IC95); `seed`, `started_at` e `target` ficam no relatório; `streams` é cadeia de dobramento, e a eficiência usa a mediana das razões de runs pareados por índice de repetição, direção e protocolo, com `efficiency_n` de pares válidos.
23. **Pcap:** análise de tráfego é do `run`; `--pcap` e `diagnostics.pcap` não valem no `diagnose`, que apenas avisa e ignora.
24. **UDP:** probe desligado por default; `udp = true` exige `udp_target`; `--udp-target` liga só na execução.
25. **`--insecure`:** flag global, restrita a comandos que abrem TLS; nunca default, sempre com aviso.
26. **Diagnóstico:** `DiagnosticsReport` é versionado e completo, mas não inclui `traffic`; análise de tráfego pertence ao `run`. `dns_compare` é opt-in.
27. **Amostras:** `--samples` carrega `Phase`, tempo decorrido e `StreamId` opcional (`None` = agregada); latência também carrega `MeasurementMethod`.
28. **Traceroute:** 3 probes por TTL, com `rtts`, `rtt_median`, `sent`, `received` e `loss` por hop.
29. **DNS:** A e AAAA separados; comparação com o resolver do sistema só com `dns_compare = true`.
30. **MonitorRecord:** carrega `probe { duration, bytes, latency_samples, sample_interval, streams, protocol, request_bytes }`; `bytes = None` significa sem teto, nunca default.
31. **Diagnóstico:** `udp` é `LatencyStats` opcional; `tcp_target`/`udp_target` são `None` quando o probe não rodou e `Some` quando rodou, mesmo com falha.
32. **Bench summary:** só combinações com `n >= 1`; `n = 0` permanece em `runs[]` com `status`, sem mediana.
33. **TTFB:** agregado no `DiagnosticsReport` e por stream em `StreamReport.ttfb`; upload e requisições sem primeiro byte ficam `None`.
34. **Alvo do traceroute:** o host de `latency_target`, sem porta; `--tcp-target` não altera o traceroute, e um alvo independente fica fora do v1.
35. **Thresholds do monitor:** só com métrica válida; ausência ou `n < 10` gera warning, não violação; exit 3 se o probe inteiro falhar, 5 se parcial sem violação e 4 se houver violação válida (4 prevalece).
36. **Features opcionais:** flag explícita sem a feature compilada falha com exit 2; capacidade vinda só do config avisa e segue sem o probe.
37. **`--server`:** atalho de preset aplicado depois do TOML e antes da validação; substitui `download_url`, `upload_url` e `latency_target` e injeta o SNI do preset `cloudflare` quando `server.sni` não estiver definido; os caps seguem o host resolvido. `custom` exige URLs explícitas e não injeta SNI; preset desconhecido é exit 2.
38. **SNI:** `server.sni: Option<String>`; efetivo = explícito → preset `cloudflare` → host de `download_url`, com derivação automática só para `https://` com hostname. `custom` não injeta nem apaga valor explícito; SNI explícito com URL `http://` ou com host IP é erro de validação (exit 2), e SNI explícito inválido também é erro; divergência com o host da URL é warning `SniMismatch`. `TargetSummary.sni` registra o valor efetivo; URL em IP ou `http://` não envia SNI.
39. **Host e esquema únicos:** `download_url` e `upload_url` têm o mesmo host e o mesmo esquema no v1; portas e caminhos podem diferir. Divergência é erro de validação, porque um único SNI cobre as duas direções; `download_sni`/`upload_sni` e esquemas separados ficam para o futuro.
40. **Redirect cross-host:** fora do v1; um redirect para outro host não é seguido e gera erro claro, porque SNI e verificação foram calculados para a origem inicial.
41. **Contratos do motor:** `TestPlan` é o plano de execução resolvido, não a `Config` inteira; a `Config` valida e constrói adaptadores (`ip_family`, `insecure`, timeouts, resolver) e o plano carrega alvo (`TargetSpec`), protocolo, fases, streams, janelas, bytes, amostragem e `pcap`. `ProbeContext` carrega `TargetSpec`, `ProtocolSelection`, fase, stream, `request_bytes`, `sample_interval`, `budget` opcional, `deadline` e `Clock`; `SampleSink` é `Clone + Send + Sync` com contador de descartes. Probes não recebem `Config`.
42. **Bench sem feature:** combinação impossível aborta com exit 2 antes da primeira execução; pular produziria matriz incompleta que parece válida.
43. **MonitorRecord:** além de `download` e `latency`, carrega `dns` e `tcp` como `PhaseStats` opcional; falha total de fase é `None`, com o motivo em `errors[]`.
44. **Monitor sem warmup:** `probe_duration` é a janela medida; o warmup de 1s pertence só ao `run`.
45. **Amostras e URL:** `--samples` só existe no `run`; `TargetSummary.download_url` guarda o template e `download_url_resolved` a URL efetiva da primeira requisição, `None` quando nenhum download foi pedido. `TargetSpec` é achatado no JSON, então `target.download_url` continua plano.
46. **Perda de latência:** `LatencySeries` carrega `sent` e `received`; timeout não vira `LatencySample` nem `Duration::ZERO`; `n = received`, `loss` e `loss_ci` derivam de `sent`, e `received = 0` é falha da fase.
47. **Outcome de throughput:** `TransferBytes { payload, application, transport }`, `requests`, `reconnects`, `ttfb` e `negotiated`; o outcome é por stream/fase, e o warmup separado alimenta `DirectionReport.warmup_bytes`, sem entrar em `requests`/`reconnects` nem em `ttfb`. `StreamReport` carrega `negotiated` (`Option`), `requests` e `reconnects`; `application` é medido em HTTP/1.1 e `None` em HTTP/2/3, e o agregado `TransferRates.application` só é `Some` se todas as streams com payload mediram.
48. **Protocolo negociado:** `ProtocolInfo` não carrega método; `LatencyStats.method` e `PhaseDiagnostics.method` são a fonte. `ProbeContext.protocol` é `ProtocolSelection`; `ThroughputOutcome.negotiated` alimenta `StreamReport.negotiated`, que é `Option` e fica `None` se a stream falhou antes de negociar; `DirectionReport.protocol` é o primeiro `Some` por `stream_id` na direção, `Report.protocol` segue download e depois upload, e `MonitorRecord.protocol` reflete só o download; cada um fica `None` quando a direção correspondente não negociou.
49. **Default do bench:** `bench.protocols` omitido resolve para `["http1"]` mais `"http2"` quando a feature existe; `http3` nunca é default. Lista explícita continua validada contra as features compiladas.
50. **Orçamento de bytes:** `ByteBudget` atômico por direção, compartilhado pelas streams via `ProbeContext.budget`; `reserve` aplica `min(request_bytes, alvo, cap)` e `refund` devolve o não transferido; conta só payload. No modo `duration` o warmup usa só o cap; no modo `bytes` o alvo inclui o warmup e ambos são descontados, e o medido nasce com `alvo_restante = alvo − warmup_bytes` e `cap_restante = cap − warmup_bytes`. Cap zerado prevalece sobre alvo como `ByteCapReached`.
51. **Portas efetivas e validação de alvo:** `diagnostics.tcp_target`, `latency_target = "auto"` e o fallback TCP usam host e porta efetivos de `download_url`; alvo explícito sem porta herda essa porta. 443 é só o default de `https` sem porta e 80 de `http` sem porta. Todos os alvos (`latency_target`, `tcp_target`, `udp_target`, `dns_server`) passam por um parser `host[:porta]` único, com IPv6 entre colchetes, sem esquema/caminho/credenciais e porta 1–65535; sintaxe inválida é exit 2 antes de sockets, e falha de resolução/conexão em runtime continua erro de fase.
52. **Terminação da direção:** precedência `Cancelled` > `ByteCapReached` > `ByteTargetReached` > `DurationElapsed` (qualquer stream no deadline) > `Error` (qualquer stream falhou) > `ServerEnded` (todas por fim de servidor); é total para qualquer combinação de streams.
53. **Tráfego de aplicação:** `header_bytes` e `overhead_ratio` são `Option`; `header_bytes` só é `Some` se toda fase com payload positivo for HTTP/1.1 com header medido, e em HTTP/2/3 ou mistura fica `None`, porque o HPACK impede atribuição por stream. `overhead_ratio = (payload_bytes + header_bytes) / payload_bytes`, sempre ≥ 1.0. `payload_bytes` e as entradas de `by_phase`/`by_stream` continuam sempre presentes.
54. **Status e exit code:** `Cancelled` → 130; `Failed` (nenhuma fase crítica com medição válida) → 3; `Partial` (erro em fase crítica ou stream `Error`, com ao menos uma fase válida) → 5; `Complete` → 0. `ServerEnded` com bytes > 0 é `Complete`; com zero bytes é fase inválida (`EmptyPayload`), podendo levar a `Failed`. `DurationElapsed` normal não torna parcial; falha de probe opcional vira warning. No monitor, threshold 4 prevalece sobre 5.
55. **Erro parcial de stream:** o probe que já mediu retorna `Ok` com `termination = Error` e `error` preenchido, preservando bytes, TTFB e contadores; `Err(ProbeError)` só quando nada foi medido, e o engine sintetiza a stream zerada com `negotiated: None`. `ThroughputOutcome` e `LatencySeries` carregam `error`.
56. **Amostras de latência:** `LatencyProbe::measure` recebe `SampleSink`; o probe de latência emite `Sample::Latency`, e timers continuam fora do `Clock`.
57. **Status por comando:** `run`, `diagnose`, `monitor` e cada run do `bench` definem suas fases críticas; `BenchReport.status` agrega os runs (`Complete`/`Partial`/`Failed`/`Cancelled`, exits 0/3/5/130), e `RunError::Unsupported` → 2, `Io`/`Internal` → 1. O `DiagnosticsReport` aninhado no `run` copia o status do `Report`; sozinho, segue a regra do `diagnose`.
58. **Bytes no modo bytes:** os alvos incluem o warmup; alvo e cap são descontados por `warmup_bytes`, e alvo esgotado no warmup deixa a janela medida vazia com `ShortMeasurement`. `{bytes}` é opcional na URL: sem ele, a URL é usada como está e o orçamento conta os bytes reais.
59. **Sinais de resposta:** `StreamReport.signals: Option<ResponseSignals>` carrega `age`, `cache_status` e `content_encoding` da primeira resposta; `CacheCdn` e `UnexpectedEncoding` derivam deles, não de headers lidos fora do probe.
60. **Monitor herda `test.*`:** `MonitorProbe` registra `streams`, `protocol` e `request_bytes` herdados de `test`, e o `target.download_url_resolved` é preenchido pelo download do probe.
61. **TLS do diagnose:** só abre TLS quando `download_url` é `https`, usando host e porta efetivos; com `http://`, `tls` é `None` e o warning é `TlsSkipped`. `download_url` e `upload_url` têm o mesmo esquema no v1, porque um único SNI cobre as duas direções.
62. **Totais por camada:** `DirectionReport` e `StreamReport` carregam `application_bytes: Option<ByteCount>` (mesmo gate de `rates.application`) e `transport_bytes: ByteCount`. `DirectionReport.bytes` continua sendo payload; a saída humana e o JSON leem os contadores, nunca `taxa × duração`.
63. **Duração efetiva da direção:** é o wall-clock entre o início da primeira stream medida e a parada da última ativa; as taxas da direção são soma de contadores / wall-clock e o gate de `ShortMeasurement` usa esse valor. `effective_duration = 0` zera `payload_goodput`/`transport_payload` e deixa `application` em `None`, sem divisão por zero.
64. **Validade de fase:** throughput só conta com payload > 0 e duração > 0; latência só com `received > 0`. `ServerEnded` com zero bytes gera `EmptyPayload` e a limitação `EmptyBody`, e vira `Failed` quando não sobra fase crítica válida.
65. **Exit do bench:** 0 só com todos os runs `Complete`; 5 se ao menos um run é válido e algum não está completo; 3 se nenhum é válido; 130 cancelado; 2 config/feature. `BenchReport.status` é `Cancelled` quando o token dispara, com precedência sobre os demais.
66. **Diagnóstico e amostragem:** as fases críticas do `diagnose` são só as habilitadas pelos toggles (`dns`, `tcp_connect`, `tls` em `https`, `ttfb`, `icmp`); nenhum probe habilitado é erro de config (exit 2). `sample_interval` fica entre 100 ms e 1 s e não excede `duration`/`probe_duration`.
67. **Escopo de `--server`:** flag global, aplicada depois do TOML e antes da validação, para `run`, `diagnose`, `monitor` e `bench`.
68. **Protocolo por direção:** `DirectionReport.protocol` é o primeiro `Some` por `stream_id` na direção; o top-level segue download e depois upload e fica `None` se nenhuma direção negociou.
69. **Encoding esperado:** `UnexpectedEncoding` só aparece para `Content-Encoding` fora de `identity`/`gzip`/`br`/`zstd` (case-insensitive); coding suportado é registrado em `signals` e não vira limitação. `overhead_ratio` só existe com payload > 0 e `header_bytes: Some`; `ramp_up` é `None` sem `steady_state` positivo.
70. **Escopo dos totais e overhead:** todo o `traffic.app` (payload, header, stalls, burstiness) e o pcap cobrem a execução completa, incluindo o warmup; `by_stream` e `DirectionReport` cobrem só a janela medida. `overhead_ratio` só existe com `payload_bytes > 0` e `header_bytes: Some`; `burstiness` é `None` sem amostras de 100ms; `PcapTrafficReport.overhead_ratio` é `None` sem pacotes, com payload zero ou captura incompleta (`wire_bytes < payload_bytes`), caso que gera `PcapIncomplete`.
71. **DNS estruturado:** `PhaseDiagnostics.rcode: Option<DnsRcode>` (`NoError`, `NxDomain`, `ServFail`, `Refused`, `Other(u16)`), preenchido só por DNS; `Some` quando todas as respostas da família concordam, `None` só quando divergem (com `DnsInconsistentRcode`), e timeout total continua `Err(ProbeError::Timeout { phase: Phase::ResolveDns })`, com `PhaseError.kind = ErrorKind::Timeout`.
72. **Reprodutibilidade do bench:** `BenchReport.plan` registra mode, duration, warmup, alvos `download_bytes`/`upload_bytes` no modo bytes, request_bytes, sample_interval e caps; `MonitorProbe` registra `sample_interval`; `--format csv` tem cabeçalho e ordem fixos (7.2).
73. **Preflight e janelas:** `monitor` com protocolo explícito sem feature retorna exit 2 antes do primeiro probe; `diagnose` exige ao menos um probe crítico habilitado (UDP/traceroute não contam); latência idle cobre `min(3s, duration)` a 10 Hz (30 amostras no caso normal) e sob carga roda a 10 Hz na janela medida.
74. **Overhead de aplicação:** `overhead_ratio = (payload_bytes + header_bytes) / payload_bytes`, sempre ≥ 1.0, só com payload > 0 e `header_bytes: Some`; `header_bytes` cobre as mesmas fases de `payload_bytes`, incluindo o warmup.
75. **Saída do DNS:** o probe retorna `DnsOutcome { series, rcode }`; NXDOMAIN/SERVFAIL/REFUSED são `Ok` com `rcode`; `rcode` é `Some` quando as respostas concordam e `None` só quando divergem, com `DnsInconsistentRcode`; todas as tentativas expiradas retornam `Err(ProbeError::Timeout { phase: Phase::ResolveDns })`, nunca `Ok` sem `rcode`; no relatório, `PhaseError.kind = ErrorKind::Timeout`. `PhaseDiagnostics.rcode` recebe esse valor.
76. **Saídas do bench:** `BenchPlanSummary` guarda mode, duration, warmup, alvos de bytes, request_bytes, sample_interval e caps; `download_url_resolved` vem do primeiro run que baixou; CSV inclui totais, erros e warnings e uma linha para falha de preflight; a tabela inclui eficiência/platô e `efficiency_n`, com eficiência pareada; exit 5 cobre ao menos um run válido com algum incompleto; `Cancelled` tem precedência.
77. **Sinais e DNS por família:** `ThroughputOutcome.signals: Option<ResponseSignals>` alimenta `StreamReport.signals` e fica `None` sem resposta; o warmup não reporta sinais. `DnsOutcome.rcode` só é `None` quando as respostas da família divergem, com `DnsInconsistentRcode`; timeout total é `Err(ProbeError::Timeout { phase: Phase::ResolveDns })` e vira `PhaseError.kind = ErrorKind::Timeout` no relatório.
78. **Bufferbloat e escopo de tráfego:** `BufferbloatDirection` tem `idle`/`loaded`/deltas/`grade`/`saturated_for`/`load_fraction` opcionais; direção tentada e inválida é `Some(Inconclusive)`, não tentada é `None`. `traffic.app` e pcap são run-level com warmup; `by_stream`/`DirectionReport` são janela medida; pcap incompleto (`wire_bytes < payload_bytes`) é `None` + `PcapIncomplete`.
79. **Ownership e metadados:** `Report.errors/warnings` cobrem throughput/latência/engine e `DiagnosticsReport.errors/warnings` cobrem só DNS/TCP/TLS/ICMP/UDP/traceroute, sem espelhamento; o diagnóstico aninhado copia `schema_version`/`started_at`/`target`/`status`. `TargetSpec.preset` é a chave aplicada e `server` é só rótulo humano. SNI explícito com URL `http://` ou host IP é erro de validação (exit 2).
80. **CLI, alvos e eficiência:** `--ipv4`/`--ipv6` são globais; `--json`+`--tui`, `--tui` sem feature ou em não-TTY retornam exit 2; `latency_target`/`tcp_target`/`udp_target`/`dns_server` passam por parser `host[:porta]` (IPv6 entre colchetes, porta 1–65535, sintaxe inválida exit 2). A eficiência do bench é a mediana das razões `t(2N)/t(N)` de runs pareados por índice de repetição, direção e protocolo, com `efficiency_n` e `plateau` derivados dela.
81. **Wire run-level:** `TransferRates` tem só `payload_goodput`, `application` e `transport_payload`; `wire` não existe por direção nem por stream. O pcap registra `wire_bytes` e `overhead_ratio` da execução completa, incluindo warmup, e não rateia o total por direção.
82. **Plateau:** com `throughput(N) == 0`, `efficiency` e `plateau` são `None` e `efficiency_n = 0`; sem pares válidos mas com `throughput(N) > 0`, `efficiency = None`, `efficiency_n = 0` e `plateau = Some(false)`; com pares, `efficiency = mediana(t(2N)/t(N))/2`, `efficiency_n = pares` e `plateau = Some(ganho < 20%)`.
83. **Timeout de DNS:** `Err(ProbeError::Timeout { phase: Phase::ResolveDns })`; `ErrorKind::Timeout` é só a classificação no `PhaseError`.
84. **Protocolo do monitor:** `MonitorRecord.protocol` reflete só o download do probe e fica `None` se ele não negociou; `Report.protocol` segue download e depois upload.
85. **Warmup nos dois modos:** `warmup` entre 0s e metade de `duration` em `duration` e `bytes`; no modo bytes, `duration` é o teto de segurança e o limite impede o warmup de consumi-lo inteiro. `warmup = 0` é válido.
86. **Falha de decode:** corpo com coding suportado que não decodifica gera `ErrorKind::Decode`, `termination = Error` e bytes preservados; `UnexpectedEncoding` fica restrito a valor desconhecido no header.

---

## 13. Definition of Done

- [ ] `netscope run` mede download, upload, latência, jitter, perda (`Option`), DNS, TCP, TLS, TTFB agregado e por stream (`StreamReport.ttfb`), bufferbloat e qualidade.
- [ ] Modos `duration` e `bytes` funcionam; `duration` exclui `warmup`; no modo bytes o alvo inclui o warmup e `alvo − warmup_bytes`/`cap − warmup_bytes` formam o orçamento medido; alvo esgotado no warmup gera `ShortMeasurement`; `request_bytes`, alvo agregado por direção, cap com `warmup_bytes`, `TerminationReason` e `effective_duration` são registrados; o `ByteBudget` compartilhado aplica `min(request_bytes, alvo, cap)`, devolve o não transferido com `refund` e distingue `ByteTargetReached` de `ByteCapReached`; URL sem `{bytes}` é aceita e usa os bytes reais.
- [ ] Três taxas por direção são reportadas; os totais `application_bytes`/`transport_bytes` fecham com a soma das streams; `wire_bytes`/`overhead_ratio` ficam só no pcap run-level e não existem sem pcap; upload é client-observed; `application` é `None` em HTTP/2/3 e o agregado `TransferRates.application` só é `Some` quando todas as streams com payload mediram; `effective_duration` da direção é o wall-clock da janela e `effective_duration = 0` não gera divisão por zero.
- [ ] Alvos derivados usam a porta efetiva de `download_url`: `diagnostics.tcp_target`, `latency_target = "auto"`, fallback TCP e bufferbloat não fixam 443 fora de HTTPS sem porta; alvo explícito sem porta herda a porta da URL.
- [ ] Stream que falha antes de negociar fica com `StreamReport.negotiated: None` e continua no relatório; a terminação da direção segue a precedência de 4.2.
- [ ] `ThroughputOutcome` expõe `TransferBytes`, `requests`, `reconnects`, `ttfb`, `signals`, `negotiated` e `error`; `LatencySeries` carrega `samples`/`sent`/`received`/`error`, `LatencyStats` carrega `sent`/`n` e perda derivada; timeout não é amostra e `received = 0` é falha de fase; falha após medir retorna `Ok` com `termination = Error` e parcial preservado, e `Err` só sintetiza stream zerada.
- [ ] Métodos de latência não são misturados; jitter é MAD; perda é `Option`; `loss_ci` usa Wilson com `sent >= 30`; IC e variabilidade têm gates; latência idle cobre `min(3s, duration)` a 10 Hz.
- [ ] Bufferbloat só emite grau com os gates completos; direção tentada sem insumos vira `Some(Inconclusive)`, com `grade`, `idle`, `loaded`, deltas, `saturated_for` e `load_fraction` nulos quando indisponíveis, e direção não tentada fica `None`.
- [ ] `QualityReport` classifica confiança e lista limitações do servidor sem veredito definitivo; `CacheCdn` e `UnexpectedEncoding` vêm de `StreamReport.signals`, com `age`/`cache_status`/`content_encoding` da primeira resposta ou `None` sem resposta; coding suportado (`gzip`/`br`/`zstd`) não vira limitação, e corpo inválido com coding suportado gera `ErrorKind::Decode` com bytes preservados.
- [ ] Fase de throughput exige payload > 0 e duração > 0, e fase de latência exige `received > 0`; `ServerEnded` com zero bytes gera `EmptyPayload`/`EmptyBody` e nunca um `Complete` vazio; `ramp_up` é `None` sem `steady_state` positivo.
- [ ] `diagnose`, `monitor` e `bench` funcionam com saída humana e JSON/JSONL; `diagnose --json` emite `DiagnosticsReport` versionado (sem `traffic`), com DNS A/AAAA e `rcode` preenchido para NXDOMAIN/SERVFAIL e `None` só em divergência (com `DnsInconsistentRcode`), UDP opcional como `LatencyStats`, `tcp_target`/`udp_target` efetivos (`None` = probe não executado), TLS com campos opcionais (`handshake`/`version`/`cipher_suite` nulos em falha total + `error`), TLS só em `https` (com `http://`, `None` + `TlsSkipped`) e falha isolada; `bench` mostra eficiência/platô por direção, com `efficiency_n` de pares válidos, `plateau: null` só quando `throughput(N) = 0` e `Some(false)` sem pares, e emite `BenchReport` com `status`, `seed`, `target`, `plan`, `runs[]` com `errors`/`warnings` e `ci95` (runs default 10), com `summary` só para combinações `n >= 1`; o exit do `bench` é 0 só com todos os runs completos, 5 com ao menos um válido e algum incompleto e 3 sem nenhum válido; CSV tem cabeçalho, ordem, totais, erros/warnings e linha de falha de preflight fixos; `plan` inclui alvos de bytes e `download_url_resolved` do bench vem do primeiro run que baixou; `--samples` inclui `Phase`, tempo e `StreamId` opcional; `monitor` mede latência idle antes do download e grava `MonitorRecord` com `probe { duration, bytes, latency_samples, sample_interval, streams, protocol, request_bytes }`, `bytes = None` sem teto, `download_url_resolved` preenchido e `violations`, avaliando `min_download` com `effective_duration >= 0,5s` mesmo com cap e registrando `protocol` só do download.
- [ ] `run --pcap` registra `wire_bytes` e metadados; sem pcap, o bloco de fio não existe; captura incompleta (`wire_bytes < payload_bytes`) deixa `overhead_ratio: None` e gera `PcapIncomplete`; `diagnose` ignora `diagnostics.pcap` com warning.
- [ ] `--insecure` é global, restrito a comandos com TLS, nunca default e sempre com aviso; UDP só roda com `udp = true` + `udp_target` ou `--udp-target`.
- [ ] Tráfego de aplicação traz `by_phase` e `by_stream`, com payload sempre presente; `header_bytes` agregado só existe quando toda fase com payload positivo é HTTP/1.1 com cabeçalho medido, e fica `None` em HTTP/2/3 ou mistura; `by_phase`/`by_stream` preservam o header individual; `overhead_ratio = (payload+header)/payload`, `None` com payload zero ou sem cabeçalho.
- [ ] Traceroute registra 3 probes por TTL (`rtts`, `rtt_median`) e perda por hop (`sent`/`received`/`loss`), usando o host de `latency_target` sem porta.
- [ ] `monitor` não faz warmup: `probe_duration` é a janela medida e o ciclo é DNS + TCP + latência idle + download; o custo de ~1,2 GB/h com 100 MB a cada 5 min se mantém.
- [ ] `monitor` avalia thresholds só com métrica válida; ausência ou `n < 10` vira warning, sem `violations` e sem exit 4; probe inteiro falho retorna 3, parcial sem violação retorna 5 e violação válida retorna 4.
- [ ] Flags `--pcap`, `--traceroute` e `--udp-target` sem a feature compilada falham com exit 2; a mesma capacidade vinda do config avisa e segue sem o probe; no `bench`, protocolo sem feature aborta com exit 2 antes da primeira execução, e `bench` sem flags usa o default válido para a build (`http1` e, se existir, `http2`).
- [ ] `--server <preset>` substitui `download_url`, `upload_url` e `latency_target` e injeta o SNI do preset `cloudflare` quando `server.sni` não estiver definido, após o TOML e antes da validação; `custom` exige URLs explícitas, não injeta SNI e preset desconhecido retorna 2.
- [ ] SNI efetivo segue explícito → preset → host, com derivação só em HTTPS hostname; `TargetSummary.sni` o registra, SNI explícito inválido falha, SNI explícito com `http://` ou host IP é erro de validação (exit 2), divergência gera warning e URL em IP/`http://` não envia SNI.
- [ ] `download_url` e `upload_url` têm o mesmo host e o mesmo esquema; divergência falha em `server.upload_url`; redirect cross-host não é seguido.
- [ ] Config TOML validada, com defaults, precedência, `request_bytes`, `warmup` 0..=duration/2 nos dois modos, `ip_family` com `--ipv4`/`--ipv6` globais, `dns_compare`, `udp`/`udp_target`, `probe_bytes` (`"none"` sem teto), caps por host (público 200 MB/100 MB, máx. 2 GB/1 GB; custom opcional/sem cap), `bench.streams` em cadeia, `bench.runs`, parser `host[:porta]` dos alvos e erros por campo.
- [ ] Threshold de monitor violado retorna exit 4 ao final, com ou sem `--fail-fast`.
- [ ] Resultado parcial é representado com `status`, `errors`, `warnings` e exit code 5; `status`/exit code seguem a derivação de 5.4 por comando; `BenchReport.status` e `RunError` (2/1) são consistentes com os códigos.
- [ ] TUI opcional funciona no Windows Terminal; `--json` + `--tui`, `--tui` sem a feature e `--tui` em não-TTY falham com exit 2 e mensagem clara, sem quebrar o build CLI-only.
- [ ] Build padrão no Windows não exige Administrador nem Npcap; ICMP negado por permissão cai para TCP e é rotulado; elevação não é pré-requisito.
- [ ] TLS usa o trust store do usuário no Windows com fallback `webpki-roots`; CA instalada apenas em `LocalMachine` não é garantida; provider `ring`; pcap/traceroute são opt-in.
- [ ] Nenhum `unwrap`/`expect`/`panic` em código de produção.
- [ ] Clippy pedantic, rustfmt, rustdoc e `cargo deny` passam.
- [ ] Testes unitários, de integração e property-based verdes nos 3 SOs, incluindo IC, Wilson, backpressure, rate limit, truncamento e platô.
- [ ] Benchmarks compilam e têm baseline documentado.
- [ ] Documentação de arquitetura, metodologia, configuração e testes publicada.
- [ ] Nenhum payload capturado/gravado; pcap é opt-in e não há coleta de metadados públicos no v1.
- [ ] Saída humana, erros e documentação em pt-BR; chaves JSON/TOML e identificadores em inglês.
- [ ] Não há threads permanentes de estatística/store; canais são limitados e o descarte é contado.
- [ ] Documentação declara que proxy corporativo/PAC/NTLM/Kerberos, MSI/GPO e CA instalada apenas em `LocalMachine` não são suportados no v1.

