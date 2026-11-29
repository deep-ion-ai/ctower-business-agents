# ctower-business-agents: especificação do MVP standalone

- **Data:** 2026-11-11
- **Status:** proposta, aguardando revisão
- **Repositório:** `deep-ion-ai/ctower-business-agents`

## 1. Contexto e objetivo

Analistas de requisitos e de negócio que atuam em sistemas legados trabalham sem acesso prático à única documentação confiável desses projetos: o código-fonte e o banco de dados. Documentos de especificação estão desatualizados ou não existem, e as pessoas que conheciam as regras saíram.

Hoje o uso de IA por esse público costuma ser um chat genérico: cola-se um trecho de documento ou de e-mail e recebe-se uma resposta convincente, sem nenhuma relação verificável com o que o projeto faz de fato. Não há gestão do que foi perguntado, nem rastreabilidade, nem reaproveitamento do que foi descoberto.

**Objetivo:** um aplicativo desktop, instalado e configurado pelo próprio analista, que organiza e governa análises sobre um sistema legado (perguntas, regras de negócio de uma funcionalidade, impacto de uma demanda), conduzidas pela IA que o analista já assina, **a partir do código**, com **evidência citada para cada afirmação**, e que guarda o resultado em **documentos padronizados** numa base de conhecimento local.

O projeto nasce da experiência com o [ctower-agents](https://github.com/deep-ion-ai/ctower-agents) (orquestração de agentes de código) e de bases de conhecimento de engenharia reversa mantidas à mão em Markdown. É um produto separado, para outro público, e começa deliberadamente simples.

### Critérios de sucesso

1. Um analista sem experiência com terminal, com o Claude Desktop instalado e uma assinatura pessoal, instala o app, cadastra o projeto e recebe a primeira análise com evidências em menos de 15 minutos, sem ajuda de alguém de TI. Um analista que prefere o Claude Code no terminal faz o mesmo sem abrir mão do terminal.
2. Toda afirmação de uma análise aponta para pelo menos um trecho de código, schema ou documento que a sustenta, ou está marcada explicitamente como "a confirmar".
3. Uma análise de impacto de uma demanda típica sai como documento padronizado, guardado na base do analista e exportável (Markdown e Word), sem que o analista escreva prompt.
4. Uma análise retomada dias depois, em outra sessão de IA, continua de onde parou, sem perder afirmações, evidências ou perguntas.

### Princípios

- **Simples antes de completo.** Um usuário, uma máquina, sem servidor nosso, sem conta nossa. Cada passo de instalação ou configuração a mais é um ponto de abandono.
- **Usa a assinatura que o analista já tem.** A maioria desse público usa contas pessoais de IA; cobrar por API inviabiliza a adoção. A conversa acontece no aplicativo oficial do provedor; o nosso app não oferece login nem intermedeia credenciais.
- **O app governa, a IA conversa.** Demandas, análises, documentos e base de conhecimento são do app. A conversa pode acontecer em mais de um cliente de IA sem perder nada.
- **O analista escolhe como conversar, e o app recomenda o CLI.** Claude Code no terminal embutido é a **experiência completa**: conversa, documento ao vivo, evidências e governança numa janela só, no nosso app. Claude Desktop atende quem não quer terminal, ao custo de alternar entre dois aplicativos. Os dois têm as mesmas ferramentas, o mesmo roteiro e os mesmos documentos.
- **Fluxos guiados, não prompt livre.** O analista escolhe o que quer fazer ("analisar impacto", "explicar funcionalidade"); o roteiro é do produto.
- **Sem evidência, não é fato.** O agente distingue o que viu no código do que está inferindo, e a interface deixa essa diferença visível.
- **O produto analisa, não desenvolve; o analista é responsável pelo repositório.** O prompt orienta o agente a não alterar código e a registrar sugestões de alteração. O app não bloqueia ferramentas por padrão: avisa quando a pasta do projeto foi alterada. A proteção técnica existe como opção.
- **Documentos padronizados por construção.** O agente registra dados estruturados; o app monta os documentos a partir de templates. O padrão não depende da obediência do agente.
- **Arquivos são a fonte da verdade.** A base de conhecimento é uma pasta de Markdown com frontmatter, legível e útil mesmo sem o app. O banco local é só índice.
- **O analista assina o resultado.** O agente produz rascunhos; o documento final é revisado e aprovado por uma pessoa.

## 2. Público

- **Analista de requisitos / analista de projetos:** recebe demandas de mudança em sistemas legados e precisa descrever o que muda, levantar regras existentes e escrever histórias com critérios de aceite. Lê pouco ou nenhum código.
- **Analista de negócio / product owner:** precisa entender como o projeto trata um caso de negócio hoje ("o que acontece com um contrato cancelado no meio do ciclo de faturamento?").
- **Usuário secundário:** desenvolvedor que valida uma análise e confere as evidências.

Ambiente típico: notebook (Windows ou macOS), assinatura pessoal de IA, acesso de leitura ao repositório do projeto.

## 3. Escopo

### MVP

- App desktop (Windows x64 e macOS), instalação por usuário, sem permissão de administrador.
- Cadastro de **projetos**: um projeto é uma ou mais pastas locais com código-fonte, scripts de banco e documentos. O analista aponta para pastas que já existem na máquina.
- **Base de conhecimento** em Markdown padronizado, numa pasta escolhida pelo analista (seção 7).
- **Mapeamento estrutural** do projeto (inventário, linguagens, rotinas, tabelas, referências), sem IA.
- **Servidor MCP local** do app, com as ferramentas de análise, a validação de evidências e o acesso à base de conhecimento.
- **Dois clientes, à escolha do analista** (preferência padrão nas configurações, trocável a cada análise), ambos com o ambiente já preparado:
  - **Claude Code CLI no terminal embutido (recomendado):** experiência completa num aplicativo só (seção 6.4); também no terminal do próprio analista;
  - **Claude Desktop** (aba de código), aberto pelo app por link, para quem não quer terminal; a conversa fica no Desktop e o documento no nosso app (seção 6.3).
- Três fluxos guiados:
  1. **Perguntar ao sistema:** pergunta livre, resposta com evidências.
  2. **Explicar funcionalidade:** regras de negócio, entradas, saídas, validações e casos de exceção de uma funcionalidade.
  3. **Analisar impacto de uma demanda:** a partir do texto da demanda, o que muda, onde, quais regras existentes são afetadas, riscos e perguntas para o solicitante.
- **Sugestão de alteração** como saída de primeira classe: quando o analista pede "corrige isso", o agente registra a proposta para o time de desenvolvimento em vez de alterar o código.
- **Documentos padronizados** por tipo, gerados pelo app a partir de templates editáveis, com revisão, aprovação, exportação para Markdown e Word e publicação da base aprovada num repositório git (branch própria e PR/MR), que volta para as análises seguintes como documentação publicada (seção 7.4, épico #273).
- **Governança das sessões** pelos hooks do Claude Code: estado (em andamento, aguardando o analista, concluída), identificador da sessão e retomada.
- **Aviso de alteração no repositório:** se a pasta do projeto tiver arquivos alterados depois de uma sessão, o app mostra quais, o diff e a opção de desfazer.

### Fase 2 (ainda standalone)

- **Laço de agente próprio** no app, com as mesmas ferramentas: ChatGPT Plus/Pro pelo programa "Sign in with ChatGPT" da OpenAI e, para uso corporativo, chave de API da Anthropic, Amazon Bedrock ou Google Vertex AI.
- Integração com Jira e GitLab/GitHub para publicar o documento como comentário ou anexo da issue. Ler a demanda pela chave e publicar a base aprovada num repositório já existem (`docs/repositorios.md`).
- Fluxos **revisar história** e **gerar critérios de aceite e cenários de teste** (histórias com critérios de aceite: fluxo `historias`, #115, com documento próprio do tipo `historias`, identificador estável `HU-NNNN` por história e cada critério ligado às afirmações e às regras `RN-…`; cenários de teste: fluxo `cenarios`, #117, com documento próprio do tipo `cenarios-teste`, tabela de decisão, partição de equivalência e valores-limite lidos do código, identificador estável `CT-NNNN` por cenário ligado à regra e à evidência do limite, e exportação em CSV, uma linha por cenário).
- **Ambiente de teste do projeto**, para simular o uso e não deixar a análise limitada ao código: URL da aplicação em teste e usuários de teste com o perfil de cada um. Primeira etapa: só aplicações web com login por usuário e senha, cadastro na aba "Ambiente de teste" do projeto, sem nada exposto ao agente ainda (seção 9).
- **Importação de bases existentes** em Markdown (catálogos de regras, casos de uso, memórias de engenharia reversa), com revalidação das evidências contra o código atual.
- Conexão a um banco de dados para extrair o schema, além de arquivos DDL.
- Busca semântica (embeddings) sobre a base de conhecimento, só se a busca textual se mostrar insuficiente (seção 7.5).

### Edição comercial (EE), futura e condicionada à adoção

Fora deste repositório. Só registrada aqui para orientar decisões do núcleo:

- Servidor compartilhado, multiusuário, com a mesma lógica do núcleo.
- Base de conhecimento compartilhada por equipe e por projeto.
- Controle de acesso, trilha de auditoria centralizada, políticas de uso.
- Uso de assinatura pessoal em produto pago exige acordo com o provedor (seção 9); a EE deve assumir chave de API ou provedor de nuvem como padrão.

### Fora de escopo

- Desenvolvimento: gerar ou alterar código, abrir PR de código, fazer push em branch de código. A única escrita em repositório é a publicação da documentação aprovada, pedida pelo analista: só documentos, numa branch própria e com PR/MR, nunca nas branches protegidas (seção 7.4).
- Execução do sistema analisado ou de testes. O ambiente de teste (seção 3, fase 2) só guarda onde e com quem entrar; usá-lo numa análise é uma etapa futura.
- Uso multiusuário ou sincronização entre máquinas (a base pode ficar numa pasta sincronizada ou num repositório git, por conta do analista). A documentação aprovada publicada num repositório chega às bases de outros analistas do projeto pela sincronização, como fonte externa só leitura (seção 7.4); a base em si continua de cada analista.
- Embutir, instalar ou modificar o binário do Claude Code, ou intermediar o login do analista em qualquer provedor.

## 4. Fluxos

Os exemplos usam um sistema fictício de faturamento ("Faturamento Exemplo").

### 4.1 Primeiro uso

1. O analista instala o app e o abre.
2. O analista escolhe como prefere conversar com a IA. O app apresenta o Claude Code no terminal embutido como recomendado ("tudo numa janela só") e o Claude Desktop como opção para quem não quer usar terminal ("conversa no Desktop, documento aqui"). O app verifica se o cliente escolhido está instalado e logado; se não estiver, mostra o passo a passo oficial (página de download do Desktop ou comando de instalação do Claude Code) e pede que o analista faça login com a própria conta, pelo fluxo do próprio cliente.
3. O analista escolhe a pasta da **base de conhecimento** (padrão sugerido: `Documentos/ctower-business`). Pode ser uma pasta sincronizada ou um repositório git próprio. O app recusa pasta temporária, o diretório de dados do app e pasta dentro do repositório (ou das pastas) de um projeto cadastrado; no cadastro, recusa também o projeto cujo repositório contém a base.
4. O analista cadastra o projeto: nome e uma ou mais pastas. O app mostra o que vai analisar (contagem de arquivos por tipo) e o que vai ignorar (binários, dependências, arquivos com segredos), e permite ajustar.
5. O app prepara o ambiente do projeto, com consentimento (seção 6.2): registra o servidor MCP e os hooks. O único arquivo criado na pasta do projeto é o `.claude/settings.local.json`, pessoal e fora do versionamento (seção 6.2).
6. O mapeamento estrutural roda com barra de progresso (sem IA, sem custo).
7. O app mostra o mapa do projeto e sugere uma primeira análise.

### 4.2 Iniciar uma análise

1. O analista escolhe o fluxo e informa a entrada (pergunta, funcionalidade ou texto da demanda).
2. O app cria a análise (identificador, fluxo, entrada) e o documento em rascunho na base.
3. O app abre o cliente escolhido, na pasta do projeto, com um pedido curto já preenchido ("Inicie a análise A-0193 pelo ctower"):
   - **Claude Desktop:** por link; o analista confirma a pasta e envia (duas confirmações do próprio Desktop, que não podem ser puladas);
   - **Claude Code no terminal embutido:** o app inicia a sessão já com o pedido;
   - **Claude Code no terminal do analista:** o app oferece o comando pronto para copiar (`cd <pasta> && claude "Inicie a análise A-0193 pelo ctower"`) ou o link `claude-cli://`, que abre o terminal com o pedido preenchido.
4. Em qualquer caso, a sessão recebe o mesmo ambiente: o MCP e os hooks estão na configuração do Claude para aquela pasta, não no jeito de abrir.
5. O agente chama `iniciar_analise`, recebe o roteiro do fluxo e o contexto da base, e trabalha.
6. Enquanto isso, o app acompanha pelos hooks (sessão ativa, aguardando o analista, concluída) e atualiza o documento a cada afirmação registrada.

### 4.3 Perguntar ao sistema

Exemplo: "Como é calculada a multa por atraso de pagamento?"

O agente consulta a base e o mapa, lê os trechos que decidem o comportamento e registra cada regra com `afirmar`. No chat, o analista recebe um resumo com as regras numeradas, um exemplo com números e as perguntas em aberto, mais o link para o documento completo. No app, o analista marca afirmações como **confirmadas** (viram regras na base), **incorretas** (com comentário) ou pede aprofundamento.

### 4.4 Explicar funcionalidade

O resultado é um documento negocial da funcionalidade: objetivo, atores e telas, fluxo principal, fluxos alternativos, exceções, regras de negócio (cada uma com evidência), dados lidos e gravados, integrações e perguntas em aberto.

### 4.4.1 Mapa de funcionalidades

Num sistema que o analista ainda não conhece, falta saber quais funcionalidades existem antes de explicar uma. O **mapa de funcionalidades** (#208) é um item próprio do menu lateral e um cadastro do projeto, **não uma análise**: não tem A-NNNN, revisão de análise nem aprovação. Ele parte dos **pontos de entrada** que o app acha no mapa estrutural, sem IA (`cba_index::Mapa::pontos_de_entrada`: telas, endpoints, lotes, rotinas de banco públicas, serviços e integrações, com a chave estável `<arquivo>#<nome qualificado>`), e o agente os agrupa em **funcionalidades com nome de negócio** (um objetivo do usuário, com um ou mais pontos de entrada), por **área** (as do `projeto.md` ou propostas pelo agente). Cada funcionalidade tem descrição, atores, pontos de entrada com evidência, dados lidos e gravados e relacionadas, e um identificador estável `F-<SIGLA>-NNN` (a sigla da área, como nas regras).

- **Estado:** `funcionalidades/mapa.estado.json`, alterado sob trava pelo app e pelo servidor MCP; o documento `funcionalidades/mapa.md` é remontado a cada mudança (índice por área, funcionalidades com a situação, pontos justificados) e entra no índice e na busca. Como o mapa é persistente, uma sessão nova continua o mesmo mapa e os identificadores nunca são reaproveitados (descartadas e juntadas guardam o número).
- **Sessão de mapeamento:** a tela abre o terminal do Claude com o pedido de `iniciar_mapeamento` (o recorte opcional, pasta ou área, e a orientação do analista). Projetos grandes são mapeados por partes.
- **Completude, sem IA:** `concluir_mapeamento` cruza os pontos do recorte com os atribuídos e os justificados e recusa enquanto sobrar algum, listando quais. O agente atribui, cria uma funcionalidade ou justifica (código morto, utilitário, outro motivo).
- **Revisão:** na tela, o analista aceita, edita (nome, área, descrição), junta, divide ou descarta cada funcionalidade, e pode desfazer uma justificativa. Registrar de novo uma funcionalidade (pelo `id` ou por um ponto de entrada dela) a substitui e a devolve para revisão; a tela marca as que perderam todos os pontos de entrada no código.
- **Explicar:** cada funcionalidade tem a ação "Explicar", que abre o fluxo `explicar` com ela preenchida. Aprovada a explicação, o documento negocial vai para `funcionalidades/<area>/<tema>/negocial.md` e fica ligado à funcionalidade. A funcionalidade guarda os documentos ligados numa lista, um por tipo do catálogo de entregáveis (`documentos`: tipo e caminho, #461); o estado no formato 1, com o campo único `documento`, é lido e migrado para a lista como o tipo `documento-negocial`, sem perder o vínculo. O negocial é um documento vivo (7.3.2, #465): a primeira explicação aprovada grava o arquivo e registra a v1.0 ("Versão inicial, da explicação A-NNNN"); a seguinte não sobrescreve o publicado, vira a proposta da versão seguinte, que passa pela revisão final e pela publicação. Explicação com o mesmo texto não muda nada.
- **Manual do usuário (#272):** no painel de uma funcionalidade aceita, "Gerar manual do usuário" abre o fluxo `manual` (análise A-NNNN ligada à funcionalidade, uma em andamento por vez). A entrada traz a funcionalidade como o mapa a descreve (descrição, atores, pontos de entrada, com as telas como prints sugeridos), a explicação aprovada, as regras confirmadas ligadas a ela e as demandas ligadas. O agente escreve em linguagem de usuário final: objetivo, quem usa, antes de começar, resultados esperados, mensagens e erros comuns e perguntas frequentes com `afirmar`, e o passo a passo com `registrar_passo_manual` (título, instrução, a tela do "print sugerido" e o resultado). O analista inclui, troca e remove o print de cada passo (colar da área de transferência, escolher ou arrastar a imagem; o app converte para PNG, até 8 MiB, com legenda e texto alternativo, e avisa para não anexar dados pessoais, porque a base pode ir para um repositório) ou dispensa o print. Os prints ficam em `funcionalidades/<area>/<tema>/manual/`, e o estado guarda o caminho. Passo sem print e sem dispensa é pendência da aprovação; aprovado, o manual vai para `funcionalidades/<area>/<tema>/manual.md` (tipo `manual`), ao lado dos prints, e não cria regras sem a escolha do analista. Quando a funcionalidade muda depois da aprovação (mapeamento alterado, explicação aprovada mais nova, regra ligada a revalidar ou afirmação do manual cujo código mudou), o painel mostra o manual "a revisar", com os motivos, sem apagar nada; "Revisar o manual" abre outro manual com os passos e os prints do aprovado. A exportação leva os prints com a legenda: no Markdown, copiados para a pasta `<nome>-imagens/` ao lado do arquivo; no HTML e no Word, embutidos (com o texto alternativo). O manual ainda não vai para a publicação no repositório de docs.
- **Dados da primeira versão:** sem `mapa.estado.json`, o app importa o `catalogo.estado.json` e as análises do antigo fluxo `mapear` ainda não aprovadas.

### 4.5 Analisar impacto de uma demanda

Exemplo de demanda: "Permitir parcelamento da fatura em até 3 vezes para clientes pessoa jurídica."

O roteiro pede ao agente que:

- separe o que o solicitante afirmou como fato do que ele supôs ("acho que", "salvo engano") e verifique as afirmações no código;
- descreva como o projeto trata o assunto hoje;
- levante o que muda em funcionalidades, dados, integrações, documentos e telas;
- registre riscos, como dados já gravados no formato antigo, integrações que recebem o formato atual e relatórios que agrupam pelos dados alterados;
- estime a abrangência (pequena, média ou grande) com justificativa e faça as perguntas para o solicitante.

Uma análise de impacto bem feita costuma **corrigir a premissa da demanda**: mostrar que parte do que o solicitante pediu já existe, ou que o impacto real é menor (ou maior) do que ele supôs. O documento deve deixar isso explícito na seção "Demanda como entendida".

**Decisões para o negócio (#452).** O que cabe ao negócio escolher (qual regra vale, se uma regra criada por uma demanda anterior continua valendo, se a mudança vale para outro público) não vira proposta em "Funcionalidades": o agente registra a decisão com `perguntar`, `tipo: "decisao"`, com 2 a 4 opções, o efeito de cada uma ("revoga a regra da demanda X", "mantém a exceção para Y") e a recomendação, se houver. As decisões abrem o documento, na seção "Decisões para o negócio", logo depois de "Demanda como entendida" (num template da base sem o marcador `{{decisoes}}`, a seção entra no mesmo lugar, com aviso); as dúvidas continuam em "Perguntas para o solicitante". Na pauta, as decisões vêm primeiro, com as opções para o analista escolher a resposta. Perguntas gravadas antes, sem `tipo`, são dúvidas.

**Hipótese não vira escopo (#452).** Uma mudança que depende de uma hipótese não verificada no código vai para `perguntar` (a dúvida, com o que a confirmaria, ou a decisão), não para "Funcionalidades". `concluir_analise` aponta como pendência a afirmação `inferido` de "Funcionalidades" que indica hipótese ("se", "pode", "possivelmente", "opcional", "preventiva") ou traz uma regra nova e não tem pergunta nem decisão vinculada (`afirmacao` do `perguntar`).

**Verificações em dados (#453).** Quando a demanda trata do estado ou do volume dos dados, o agente escreve no documento as consultas de verificação, com `registrar_verificacao`: ao menos a que reproduz a condição da regra no caso relatado e a que conta os registros na mesma situação. Cada uma leva o objetivo, o SQL, os parâmetros nomeados (o identificador do caso, como `:id_fatura`, nunca um dado real) e o que cada resultado significa para a análise, na seção "Verificações em dados", antes das perguntas, com a orientação de rodar numa sessão só de leitura. A consulta é validada ao registrar: uma instrução `SELECT` (ou `WITH … SELECT`), pela mesma validação de `consultar_dados` (crate `cba-sql`); só tabelas e colunas que `schema` conhece (os scripts do projeto e, com o banco ligado, o catálogo dele); os parâmetros do SQL declarados; identificador comparado a valor fixo e texto com cara de CPF, CNPJ ou e-mail recusados. A pergunta de verificação aponta para a consulta (`perguntar` com `verificacao`). A exportação mantém a seção com ou sem evidências. Executar a consulta é de `consultar_dados` (#440), com o banco ligado e a aprovação do analista; sem conexão, o leitor roda por conta própria.

### 4.6 Pedido de alteração

Quando o analista pede "corrige", "muda" ou "implementa", o agente não altera o código. Ele explica o que mudaria e registra uma **sugestão de alteração** com o trecho atual, o trecho proposto, o motivo e o impacto, incluindo exemplos com números. A sugestão entra no documento da análise, para o time de desenvolvimento. Se o analista insistir, a decisão é dele: o agente diz exatamente o que alterou e o app mostra o aviso de alteração no repositório.

### 4.7 Retomar uma análise

- **Mesma conversa:** o app reabre a sessão pelo identificador capturado nos hooks, no cliente escolhido: `claude --resume <id>` no terminal ou `claude --desktop --resume <id>` no Claude Desktop (este exige o Claude Code de linha de comando instalado e a sessão fechada no outro cliente). As sessões do CLI e do Desktop ficam no mesmo histórico local, então uma conversa iniciada num cliente pode continuar no outro.
- **Conversa nova (caminho garantido):** o app abre uma sessão nova com o pedido "Retome a análise A-0193". O agente chama `retomar_analise` e recebe a entrada, as afirmações, as evidências, as perguntas e as sugestões registradas até ali, mais a **memória da análise** (#143). A conversa gravada pelo Claude Code expira (`cleanupPeriodDays`, 30 dias por padrão), pode nem existir (sessão aberta com `CLAUDE_CODE_SKIP_PROMPT_HISTORY`) e fica na máquina do analista; a memória fica na base e guarda o contexto que o estado estruturado não tem: onde a conversa parou, o que foi investigado e descartado, as hipóteses em aberto, onde está o código (inclusive em repositórios fora do projeto), os combinados com o analista e as pendências. O agente a mantém com `memorizar`, nos marcos que o roteiro indica (descoberta relevante, orientação do analista, antes de concluir).

## 5. Arquitetura

```
┌──────────────────────────────── App desktop (Tauri) ─────────────────────────────────┐
│  UI (web): projetos, fluxos, análises, documentos, base de conhecimento               │
│     │ comandos Tauri                                                                 │
│  cba-app (casca: janelas, terminal embutido opcional, diálogos)                      │
│     │                                                                                │
│  cba-core ── domínio, casos de uso, eventos                                          │
│     ├── cba-kb ────── base de conhecimento: leitura e escrita dos Markdown, índice   │
│     ├── cba-docs ──── templates e montagem dos documentos, exportação (MD, Word)     │
│     ├── cba-tools ─── ferramentas de análise e validação de evidências               │
│     ├── cba-mcp ───── servidor MCP local (expõe cba-tools)                           │
│     ├── cba-index ─── inventário, extratores, mapa do projeto                        │
│     └── cba-session ─ preparo do ambiente, links do Desktop, hooks, retomada         │
└──────────────────────────────────────────────────────────────────────────────────────┘
        │ MCP (stdio) + hooks                │ MCP (stdio) + hooks           │ fase 2
  Claude Desktop, aba de código        Claude Code CLI (terminal         laço próprio
                                       embutido ou do analista)
        │ leitura                            │
  pastas do sistema analisado ───────────────┘          base de conhecimento (Markdown)
```

- **O servidor MCP é o centro do produto.** Ferramentas, validação de evidências e acesso à base vivem nele. Cada cliente de IA é só uma porta de entrada, e todos escrevem na mesma análise.
- **Um executável só.** O servidor MCP e o receptor dos hooks são o próprio executável do app, iniciado em modo `mcp` ou `hook` pelo cliente de IA. Os processos compartilham o índice SQLite (modo WAL) e o app é notificado das mudanças.
- **O núcleo não depende do Tauri.** `cba-core` e as crates abaixo dele não conhecem a UI, o que permite testes sem interface e, no futuro, um servidor EE com o mesmo núcleo.
- **Linguagem:** Rust no backend e a mesma pilha web de UI do ctower-agents.
- **Reaproveitamento do ctower-agents:** sem dependência entre os repositórios. Trechos úteis (PTY, hooks, retomada de sessão, execução de processo) são copiados e adaptados, com comentário de origem no topo do arquivo.

## 6. Agente e clientes

### 6.1 Ferramentas MCP

Operam só dentro das pastas cadastradas do projeto, respeitam a lista de exclusões e têm limites de tamanho. O cliente de IA usa também as suas próprias ferramentas de leitura e busca; as nossas acrescentam o que ele não tem.

| Ferramenta | O que faz |
|---|---|
| `iniciar_analise` | Devolve o roteiro do fluxo, a entrada e o contexto da base (regras, termos e memória da área relacionados; à parte, até 3 títulos da documentação publicada, com a origem, e o aviso quando a cópia dela está desatualizada). Recebe a análise criada pelo app (`analise`) ou, quando o analista pede direto no chat, cria uma a partir de `fluxo` e `entrada`. |
| `retomar_analise` | Devolve o estado de uma análise: entrada, afirmações, evidências, perguntas, sugestões e a memória da análise. |
| `listar_analises` | Lista as análises do projeto (identificador, título, fluxo, estado, documento), para achar a que o analista citou pelo assunto. |
| `conhecimento` | Busca na base: regras confirmadas, glossário, análises anteriores. Com `externos` (`excluir`, o padrão; `incluir`; `somente`), também a documentação publicada (cópia em `externos/`, seção 7.4): cada documento rotulado `[doc. publicada]` com o repositório, o commit e a confiança (a regra ou o termo recortado de uma página publicada, também com o trecho `página#âncora` e o link na forja), e com peso 0,5 no ranking. Sem pedir, a resposta diz quantos documentos dela casam (`externos_disponiveis`). É pista, não evidência. |
| `mapa` | Retorna o mapa do projeto ou de um módulo. |
| `estrutura` | Lista rotinas, procedures, classes e telas de um arquivo. |
| `schema` | Consulta tabelas, colunas e relacionamentos extraídos dos scripts de banco. |
| `referencias` | Onde um identificador (rotina, tabela, campo, componente) é usado. Com `profundidade` 2 ou 3, também a árvore de quem chama até os pontos de entrada, com limite de nós (#451). |
| `rastreabilidade` | Só leitura (#121): o que depende de uma regra ou de um arquivo (demandas, análises, critérios, cenários) ou a matriz de uma demanda, com as lacunas. |
| `ler_issue_da_demanda` | Só leitura (#351): a issue da demanda da análise no rastreador (situação, responsáveis, rótulos, comentários, anexos e issues ligadas), com limites e o token só no ambiente da CLI ([repositorios.md](../repositorios.md), seção "Uso nas análises"). |
| `mudancas_em_andamento` | Só leitura (#441): os PRs e MRs abertos que alteram os arquivos informados (por padrão, os das evidências), com número, título, branch, autor, data, chaves de demanda e link; o token só no ambiente da CLI ([repositorios.md](../repositorios.md), seção "Uso nas análises"). |
| `historico_do_trecho` | Só leitura (#450): os commits que criaram e mudaram um trecho (`git log -L` pelo arquivo e as linhas, ou `git log -S` por um identificador), com hash, data, mensagem e as chaves de issue da mensagem (padrões do cadastro, `padroes_de_chave`; com rastreador, o título da issue). A saída traz a origem (o mais antigo) e os mais recentes, com aviso quando corta; o autor não sai. |
| `afirmar` | Registra uma afirmação: `secao`, texto, confiança e evidências (6.5); opcionalmente as evidências de dados (`dados`, #440) e os commits de origem da regra (`origens`, #450: hash, data, mensagem e chaves no documento, o autor só no estado). |
| `perguntar` | Registra uma pergunta em aberto para o solicitante: uma dúvida (`tipo: "duvida"`, o padrão) ou uma decisão para o negócio (`tipo: "decisao"`, #452), com 2 a 4 `opcoes` (texto e efeito) e a `recomendacao`; com `verificacao`, aponta para a consulta de verificação em dados que a responde (#453). |
| `registrar_verificacao` | Análise de impacto (#453): registra uma consulta de verificação em dados (objetivo, SQL só de leitura, parâmetros nomeados e o que cada resultado significa), validada ao registrar contra o modelo de dados de `schema`; não executa a consulta. |
| `registrar_sugestao` | Registra uma sugestão de alteração: arquivo, trecho atual, trecho proposto, motivo, impacto. |
| `propor_termo` | Propõe uma entrada para o glossário (termo de negócio, sinônimos, onde vive no código). |
| `registrar_diagrama` | Registra um diagrama pelos elementos (#118): `tipo` (`estados`, ciclo de vida de uma entidade; `fluxo`, passos de um processo; ou `dados`, modelo de dados conceitual, #120), título, `secao` (as mesmas de `afirmar`), nós (chave, rótulo, papel `etapa`/`inicio`/`fim`/`decisao`, descrição e evidências; no fluxo, a `raia` do ator; no modelo de dados, a `tabela` e os `atributos` de negócio) e arestas (de, para, rótulo, descrição, condição, efeitos, confiança e evidências; no modelo de dados, a `cardinalidade` das pontas e a `origem`, `chave_estrangeira` ou `join`); no tipo `estados`, a resposta traz os achados do ciclo de vida calculados pelo app (#119). O agente não escreve Mermaid: o app gera o diagrama na montagem. No modelo de dados, a chave estrangeira é conferida contra os scripts do banco (sem ela, o registro é recusado: a relação é `join`, sempre inferida) e cada entidade é ligada ao termo do glossário que vive na tabela. `substituir` troca um diagrama já registrado. Histórias e cenários recusam. |
| `registrar_passo_manual` | Registra um passo do manual do usuário (fluxo `manual`, #272), na ordem: título no imperativo, instrução em linguagem de usuário final, a `tela` em que o passo acontece (o "print sugerido" que o analista preenche com a imagem no app) e o `resultado`. Sem `numero`, acrescenta no fim; com o número de um passo, reescreve o texto e mantém o print. Outros fluxos recusam. Os prints não passam pelo agente: o analista os inclui no app. |
| `iniciar_mapeamento` | Só leitura (#208): o roteiro do mapeamento, as áreas do projeto, os pontos do recorte (`pasta`, `area`) e o que o mapa de funcionalidades já tem. Não recebe `analise`. |
| `pontos_de_entrada` | Só leitura (#208): os pontos de entrada do mapa estrutural no recorte, com o tratamento de cada um no mapa de funcionalidades (atribuído, justificado, sem tratamento). |
| `registrar_funcionalidade` | Registra uma funcionalidade no mapa de funcionalidades do projeto (#208): nome de negócio, área, descrição, atores, pontos de entrada (cada um com evidência conferida), dados lidos e gravados, relacionadas. Sem ponto de entrada com evidência válida, recusa. Com `id` (ou um ponto que já é dela), substitui a funcionalidade e a devolve para revisão; sem, reserva o próximo `F-<SIGLA>-NNN`. |
| `tratar_ponto_de_entrada` | Atribui um ponto do mapa a uma funcionalidade já registrada ou justifica por que fica sem funcionalidade (código morto, utilitário, outro). Um ponto por vez ou em lote (#256): `pontos` (até 500 itens com a mesma forma) e `justificar_padrao` (todos os pontos sem tratamento de um `arquivo` ou de um `prefixo` de chave, com o mesmo motivo), numa única alteração do mapa (uma trava, uma remontagem do `mapa.md`, um aviso ao app); os itens válidos são aplicados mesmo que outros sejam recusados, e a resposta traz o resultado de cada um. O ponto casa pela chave, pelo nome ou, num endpoint, pela rota com ou sem o método, com tolerância (parâmetros `{x}`, `:x` e `{x:regex}`, barra final e maiúsculas não contam); ambíguo, a recusa lista os candidatos; não achado, sugere até 5 chaves parecidas, as do arquivo citado primeiro. |
| `propor_vinculo_de_issue` | Propõe a(s) funcionalidade(s) do mapa de uma issue do rastreador, com a evidência (ponto de entrada ou trecho da issue) (#270). É só proposta: aparece como sugestão da IA na tela "Vincular demandas" e o analista confirma. Funcionalidade inexistente ou fechada e evidência vazia recusam; repetir substitui a proposta. |
| `concluir_mapeamento` | Só leitura (#208): confere que todo ponto de entrada do recorte está numa funcionalidade ou justificado; recusa listando os que faltam. |
| `iniciar_versao_inicial` | Só leitura (#462): começa a versão inicial (1.0) de um documento vivo da funcionalidade e devolve o roteiro, as seções do tipo (do template embutido ou dos campos do esquema; o template do projeto, quando há), a funcionalidade do mapa (atores, pontos de entrada, dados lidos e gravados) e as regras da base ligadas a ela. Recusa tipo que não é vivo de funcionalidade e documento já publicado. |
| `registrar_versao_inicial` | Registra (#462) a versão inicial como proposta 1.0, em rascunho até a revisão final, com "Versão inicial, gerada por engenharia reversa" no que mudou e, nos arquivos citados, os dos pontos de entrada e das evidências das regras. Recusa documento já publicado ou vinculado (nunca é recriado) e texto que cita uma regra inexistente na base; chamar de novo refaz o rascunho. O caso de uso (#464) vem em `campos`, pelo esquema do catálogo, conferidos contra as regras da funcionalidade, e o texto é montado pelo app. |
| `iniciar_entregavel` | Só leitura (#463): abre a redação do entregável `E-n` da demanda (`demanda`, `entregavel`), gerado pelo analista no app: o roteiro, o esquema dos campos do tipo e a base (a análise validada com as regras confirmadas, as decisões respondidas e as perguntas em aberto; no documento vivo, a funcionalidade e a versão publicada). Não recebe `analise`. |
| `registrar_entregavel` | Registra um item no rascunho atual do entregável (#463): os `campos` passam pelo esquema do tipo, e cada regra citada em `regras` precisa ser uma regra confirmada da análise de origem (na versão inicial de um documento vivo, também as da funcionalidade); a regra inexistente, obsoleta ou de fora é recusada com a lista das permitidas. A evidência do item é copiada da regra. No tipo por demanda, cada chamada acrescenta um item; no vivo, o item é o documento inteiro e vira a proposta de versão (com `mudancas`, o que muda para o histórico). A resposta avisa as regras confirmadas sem item ("RN-FAT-005 sem história"). |
| `relatorio_de_mudancas` | Só leitura (#124): o que mudou no código entre dois pontos do repositório (`de` e `ate`: commit, tag ou branch; sem `de`, o commit gravado nas evidências da última análise aprovada; sem `ate`, a cópia de trabalho, com os arquivos novos fora do `.gitignore`), lido com o `git` local, sem IA: os arquivos alterados que a base cita e quem os cita (regras, termos aceitos, funcionalidades do mapa, itens das análises), cada regra afetada com o diff dos blocos que tocam o trecho citado e a classe da mudança (`alterado`, `removido`, `movido`, `reformatado`, `inalterado`, `novo`), e os arquivos alterados sem evidência agrupados pela área (a da funcionalidade com ponto de entrada no arquivo ou a mais citada na pasta; sem área, pela pasta), as possíveis regras novas. `regra` filtra uma regra. O app exporta o mesmo relatório como nota de mudanças em Markdown. |
| `propor_atualizacao_de_regra` | Fluxo opcional "explicar mudanças" (#124): para uma regra afetada, registra se o comportamento de negócio mudou, a explicação, a evidência no código atual (conferida como em `afirmar`) e, quando mudou, o enunciado atualizado. Não altera a regra: a proposta fica pendente no diretório de dados do app até o analista confirmar (com o texto ajustado, se quiser) ou descartar. Confirmada, a regra mantém o identificador, ganha o texto e as evidências novas, volta a `confirmada` e guarda a versão anterior em `historico`. |
| `memorizar` | Grava numa seção da memória da análise (`onde_parou`, `contexto`, `investigado`, `descartado`, `hipoteses`, `codigo`, `combinados`, `pendencias`), acrescentando um item ou substituindo a seção (o caminho para resumir). Limite de 24.000 caracteres na memória inteira: passar dele é recusado com a orientação de resumir. Análise aprovada recusa. |
| `concluir_analise` | Fecha a rodada: confere as pendências (sem afirmações ou seção obrigatória do fluxo vazia recusam; evidência que não confere mais com o código e afirmação inferida sem evidência voltam como pendência para o analista), o app monta o documento e devolve o caminho, que o agente cita na resposta, com as perguntas em aberto. |

As ferramentas de consulta (`conhecimento`, `mapa`, `estrutura`, `schema` e `referencias`) só leem e respondem em páginas, para não gastar o limite do plano: até 20 itens por página (o agente pode pedir até 50) e até 6.000 caracteres de itens no texto, com o total e o cursor da próxima página. `conhecimento` busca no índice da base (7.5), sincronizado a cada chamada; as demais leem o último mapa estrutural do projeto e, se ele ainda não existe, o geram na hora e avisam o agente. O contexto da base que `iniciar_analise` devolve sai da mesma busca.

Os fluxos guiados são ferramentas (`iniciar_analise`), e não prompts MCP, porque o suporte a prompts de servidores locais no Claude Desktop não está confirmado.

O servidor identifica o projeto pela variável `CBA_PROJETO`, que o preparo do ambiente grava no registro do servidor (6.2), ou, sem ela, pelo diretório de trabalho do processo (a pasta em que o cliente o iniciou): é o projeto cadastrado que tem uma pasta contendo esse diretório. Numa worktree do git, vale o caminho correspondente no repositório principal, e as ferramentas leem e conferem as evidências nos arquivos da worktree, que são os que o agente vê. Fora de um projeto cadastrado, o servidor conecta e lista as ferramentas, e cada chamada responde com um erro que diz ao agente o que pedir ao analista. Argumentos fora do schema e recusas (evidência que não confere, análise inexistente) voltam como resultado de erro da ferramenta, com o motivo, para o agente corrigir a chamada.

### 6.2 Preparo do ambiente

Feito pelo app no cadastro do projeto, com consentimento. O app não cria arquivos no repositório do projeto, com uma exceção: o `.claude/settings.local.json` (#302), o escopo local do Claude Code, pessoal e fora do versionamento, que vale só para as sessões daquela pasta. O app o põe no `info/exclude` do git (nunca no `.gitignore`) e o aviso de alteração o ignora.

- **Servidor MCP:** registrado na configuração do usuário do Claude Code com escopo local da pasta do projeto. A aba de código do Claude Desktop e o Claude Code de linha de comando leem a mesma configuração. Atenção: numa worktree do git, o escopo local é gravado na entrada do repositório principal, não da worktree. O app deve registrar pelo caminho que o Claude Code usa como chave e remover o registro quando o projeto for descadastrado.
- **Hooks:** `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `Notification`, `Stop` e `SessionEnd`, apontando para o executável do app. Também são compartilhados entre o Desktop e o CLI. Ficam no `.claude/settings.local.json` da raiz de cada pasta do projeto: a raiz do repositório principal, ou a própria pasta fora do git. O Claude Code lê esse arquivo na pasta em que a sessão começou e na raiz do repositório principal (também numa worktree), sem subir pelas pastas intermediárias (spike da #303, `docs/specs/2026-11-23-spike-settings-local.md`). Assim os hooks disparam só nas sessões dos repositórios e pastas cadastrados, não nos outros projetos do analista; o receptor ainda ignora, sem gravar nada, as que não estão na pasta de um projeto cadastrado (pelo `cwd` do evento ou pelo `CLAUDE_PROJECT_DIR`; uma worktree conta como o repositório principal). Nas demais, grava o estado da sessão em `<dados>/sessoes/<session_id>.json` (projeto, análise, estado, pasta para a retomada) e, quando a sessão já está ligada a uma análise, também no estado da análise. A ligação acontece no `PreToolUse` da primeira ferramenta do `cba` chamada com o argumento `analise` (normalmente `iniciar_analise` ou `retomar_analise`).
- **Edição da configuração do usuário e do arquivo local:** a gravação preserva o que já existe e é desfeita no descadastro (o arquivo local e a pasta `.claude` saem se só existiam por causa do app). As cópias de segurança e o registro do que havia antes ficam ao lado da configuração do usuário, nunca na pasta do projeto. O app nunca lê nem grava credenciais.
- **Migração das instalações anteriores (#305):** versões anteriores gravavam os hooks e as regras da proteção no `settings.json` do usuário. Na primeira abertura depois da atualização, o app prepara de novo, nas pastas, cada projeto cujo ambiente esta instalação preparou, leva as regras da proteção para os arquivos locais e só então tira do `settings.json` exatamente o que ele gravou lá, devolvendo o valor de antes pelo registro (`.cba-anterior`); sem registro (versões até a 0.4.0), só os grupos idênticos ao que o app grava. Os hooks do analista, os de outras instalações do app e um hook do app que o analista mudou ficam, e o aviso diz quais. Cada passo é idempotente: interrompida, a migração continua na abertura seguinte, e enquanto a entrada global e a local coexistem o Claude Code roda o comando uma vez só (é o mesmo). O analista vê uma vez o aviso "As configurações do CBA no Claude Code agora valem só nas pastas dos projetos cadastrados", com a lista do que mudou. Vale também com `CLAUDE_CONFIG_DIR`.

### 6.3 Cliente: Claude Desktop

- O app abre `claude://code/new?folder=<pasta do projeto>&q=<pedido>`. O Desktop abre uma sessão na aba de código com o pedido preenchido.
- O Desktop **sempre** pede confirmação de pasta recebida por link e **nunca** envia o pedido sozinho. São duas ações do analista, aceitas como custo do desenho.
- O roteiro não vai no link: os limites entram pelo hook `SessionStart` e o roteiro do fluxo pela resposta de `iniciar_analise` (seção 8).
- A aba de código roda a própria cópia do Claude Code, com versão que pode diferir da do CLI. O app não depende de recursos de uma versão específica.
- Funciona só com assinatura do Claude (não com chave de API nem provedores de nuvem) e só no macOS e no Windows x64.
- **Dois aplicativos:** a conversa acontece no Desktop e o documento, as evidências, a revisão e a aprovação ficam no nosso app. O analista alterna entre as janelas; o app minimiza isso trazendo o documento atualizado ao vivo e um botão para voltar à conversa.

### 6.4 Cliente: Claude Code CLI (recomendado)

É a experiência completa do produto. O app usa o `claude` instalado e logado pelo próprio analista, **sem modificação**, em modo interativo, de duas formas:

- **Terminal embutido no app** (PTY), na pasta do projeto, ao lado dos painéis da análise (documento ao vivo, evidências, perguntas, sugestões), como no ctower-agents. É a forma recomendada: **conversa, documento e governança numa janela só**, sem alternar entre aplicativos. Clicar numa evidência abre o trecho ao lado da conversa; confirmar uma afirmação ou pedir aprofundamento acontece no mesmo lugar. O app inicia a sessão com o pedido e acompanha pelos hooks.
- **Terminal do próprio analista** (o que ele já usa, com seu shell, tema e atalhos): o app oferece o comando pronto ou o link `claude-cli://` com o pedido preenchido. O app não controla esse terminal, mas acompanha a sessão pelos hooks e atualiza o documento pelo MCP do mesmo jeito.

Diferenças em relação ao Desktop:

- **Um aplicativo só:** no terminal embutido, tudo acontece no nosso app; com o Desktop, são dois.
- **Sem as confirmações do link:** no terminal embutido a sessão já começa com o pedido.
- **Botões que agem na conversa:** "aprofundar esta afirmação", "resumir para o solicitante" e os demais prompts prontos são enviados direto ao terminal embutido; com o Desktop, viram um link novo com o pedido preenchido.
- **Mais provedores:** o Claude Code CLI aceita assinatura, chave de API e provedores de nuvem (Bedrock, Vertex). O app não configura nem lê essas credenciais; usa o que o analista já configurou no Claude Code. Isso abre o caminho corporativo antes do laço próprio da fase 2.
- **Mais plataformas:** funciona onde o Claude Code roda, inclusive Linux e WSL.
- **Passagem para o Desktop:** o botão "Continuar no Claude Desktop" envia `/desktop`, que move a sessão para a aba de código do Desktop com o mesmo histórico (macOS e Windows x64).

Como o terminal embutido inicia e conversa com o `claude` (`cba_session::terminal`), só com opções documentadas da linha de comando:

- O terminal só abre com o ambiente preparado (servidor MCP e hooks, seção 6.2) e com o Claude Code instalado; senão, mostra o que falta e o passo a passo oficial.
- Conversa nova com `--session-id <uuid>` gerado pelo app, que guarda a última sessão de cada projeto e, ao reabrir, oferece retomá-la com `--resume <id>` (ou `--continue`, se o identificador não for conhecido). O pedido inicial vai como prompt posicional.
- A pasta do `claude` vai na frente do `PATH` do processo, porque o app aberto pelo Finder ou pelo menu Iniciar tem `PATH` mínimo.
- Prompts prontos (e o `/desktop`) são digitados na sessão viva: o texto, uma pausa curta e o Enter. Quebras de linha vão como `Ctrl+J`, a nova linha documentada do Claude Code.
- O painel lateral da análise (#185) tem duas abas. **Conversa com o agente**: o estado do agente em português, o seletor de onde a conversa roda ("Aqui no app ▾", antes o menu "Continuar a conversa" da barra), as ações rápidas (aprofundar as pendentes, outro exemplo, explicar sem termos técnicos) e o botão "Mais pedidos" (os demais prompts prontos), o terminal e a caixa "Escreva ao agente…". O terminal fica visível por padrão; esconder é uma preferência lembrada (`localStorage`, `cba.terminalVisivel`) e não encerra a sessão: o terminal continua montado, com a saída completa. A caixa e as ações usam o mesmo caminho dos prompts prontos (texto, pausa e Enter), o mesmo de digitar no terminal. **Código**: abre ao clicar num chip de evidência do documento, com o caminho, as linhas citadas em destaque, a evidência anterior e a próxima da mesma afirmação e "Abrir no GitHub/GitLab" (link da evidência no commit registrado, ou na branch cadastrada do repositório que contém o arquivo; sem repositório de código cadastrado, sem o botão).
- Com o Claude Code instalado pelo npm no Windows (`claude.cmd`), o prompt inicial não pode ter caracteres que o `cmd.exe` interpretaria (aspas, `%`, `!`, quebras de linha e, numa palavra solta, `& | < > ^ ( )`); o instalador nativo não tem essa limitação.

### 6.5 Evidências

- O conteúdo de uma análise é composto de **afirmações** registradas pela ferramenta `afirmar`, não de texto livre. Cada afirmação tem: seção do documento, texto, nível de confiança e evidências.
- Uma **evidência** é `(arquivo, linha inicial, linha final, trecho citado)`, com o caminho relativo à raiz do projeto. O servidor valida no registro: o arquivo existe dentro das pastas do projeto (também depois de seguir links simbólicos) e fora das exclusões, é texto, o intervalo é válido (até 300 linhas) e existe no arquivo, e o trecho aparece dentro do intervalo. A conferência ignora os espaços nas pontas de cada linha, os espaços repetidos e as linhas em branco, e mais nada. Guarda o hash do intervalo (SHA-256 das linhas normalizadas do mesmo jeito, para mudança de indentação ou de fim de linha não marcar a evidência como a revalidar) e o commit. Evidência inválida é recusada com o motivo e, quando possível, com a correção (as linhas em que o trecho aparece ou o conteúdo atual do intervalo), para o agente corrigir. Se uma das evidências de uma afirmação for recusada, nada é registrado.
- **Documentação não é evidência:** a pasta de docs do projeto (destino da publicação) e a cópia da documentação publicada (`externos/`) são recusadas como evidência, com o motivo e a orientação de citar o código que o documento descreve. A documentação publicada serve para achar o código mais rápido, e a divergência entre ela e o código vira pergunta.
- **Níveis de confiança:** `confirmado` (evidência direta), `inferido` (dedução a partir de evidências listadas) e `a_confirmar` (sem evidência suficiente; vira pergunta).
- **Pauta de perguntas e regra informada (#123):** o painel da demanda junta as perguntas em aberto das análises e as dúvidas das atas aprovadas, por destinatário (pessoa do catálogo ou papel), com a origem, a idade e o que cada uma bloqueia; perguntas iguais para o mesmo destinatário viram um item, sem perder as originais. A resposta registrada (texto, quem respondeu, data, fonte) fecha a pergunta em cada análise de origem (todas sob uma trava, todas ou nenhuma) e na ata. Ela pode virar regra: a regra entra **sem evidência de código**, com `informada` no frontmatter (quem, quando, fonte e perguntas de origem), o status "informada por <pessoa> (sem evidência no código)" e um aviso no início do enunciado. É a única exceção ao "sem evidência, não é fato" e fica sempre visível; a regra informada nunca é confundida com a regra de uma afirmação na aprovação. A resposta também pode validar ou invalidar uma premissa da demanda (#122). A pauta é exportada em Markdown ou Word e cada grupo vira um texto de e-mail para copiar.
- Se o arquivo mudar, o hash denuncia e a evidência, e as regras que dependem dela, aparecem como **a revalidar**.
- A revalidação roda ao abrir o projeto e sob demanda (`cba_tools::revalidacao`): confere as evidências das regras (menos as obsoletas) e das análises, marca a evidência e a afirmação como a revalidar e a regra como `a-revalidar`, desfaz a marca quando o hash volta a conferir (a afirmação volta ao estado anterior; a regra, a `confirmada`) e devolve um relatório do que mudou, com o commit gravado na evidência e o atual. Arquivos sem mudança desde o inventário não são lidos (cache dos hashes no diretório de dados).
- **O que mudou desde a última análise (#124):** `cba_tools::mudancas` compara dois pontos do repositório (ou a última análise aprovada e a cópia de trabalho) e diz, em termos da base, o que mudou: regras afetadas com o diff do trecho citado, termos, funcionalidades e itens de análise afetados, e arquivos alterados sem evidência por área. O relatório é exportável como nota de mudanças. O agente pode explicar as mudanças por regra (`propor_atualizacao_de_regra`); o analista confirma, e a regra atualizada mantém o identificador e guarda a versão anterior no `historico` do frontmatter (data, título, enunciado, evidências e motivo).

### 6.6 Laço próprio (fase 2)

Para clientes que não são o Claude Desktop nem o Claude Code, o app terá um laço de agente que chama o modelo e executa as mesmas ferramentas de `cba-tools`, numa interface de chat do próprio app:

- **ChatGPT Plus/Pro** pelo programa "Sign in with ChatGPT" da OpenAI (em preview, liberado para apps open-source e locais): login OAuth pelo navegador, consumo do plano do usuário, ferramentas próprias pela Responses API.
- **Chave de API da Anthropic, Amazon Bedrock, Google Vertex AI:** uso corporativo e base para a EE.

## 7. Base de conhecimento e documentos

### 7.1 Estrutura

```
<base>/
  _templates/                        # templates dos documentos (editáveis)
    roteiros/<fluxo>.md              # roteiro de cada fluxo (editável, seção 8)
    prompts/<id>.md                  # prompts prontos (editáveis, seção 8)
  <projeto>/
    projeto.md                       # visão, áreas, estado, próximo passo
    regras-do-projeto.md             # regras do projeto para o agente (seção 8)
    glossario/<termo>.md             # negócio → código
    regras/RN-<AREA>-<NNN>.md        # uma regra por arquivo
    areas/<area>/memoria.md          # memória de uma área funcional
    funcionalidades/mapa.md          # mapa de funcionalidades (F-<SIGLA>-NNN), montado do estado
    funcionalidades/mapa.estado.json # estado do mapa: as funcionalidades e os identificadores
    funcionalidades/documentos.estado.json # documentos vivos (#461): versões, proposta e histórico
    demandas/D-NNNN-<slug>/entregaveis.estado.json # entregáveis gerados na demanda (#463): rascunhos, revisão e envios
    demandas/D-NNNN-<slug>/entregaveis/E-<n>-<tipo>.md # entregável por demanda publicado depois da revisão final
    funcionalidades/<area>/<tema>/   # documento negocial (negocial.md), manual do usuário (manual.md),
                                     # casos de uso, rastreabilidade
    funcionalidades/<area>/<tema>/manual/  # prints do manual do usuário (PNG), ao lado do manual.md
    analises/<id>.md                 # análises de impacto, perguntas, explicações
    analises/<id>.estado.json        # estado da análise: sessões, afirmações, evidências, perguntas, sugestões
    analises/<id>.memoria.md         # memória de trabalho do agente (fora do índice), devolvida na retomada
    sugestoes/<id>.md                # sugestões de alteração
    externos/<repositorio>/          # cópia só leitura da documentação publicada (seção 7.4):
                                     # um arquivo por bloco das páginas (<página>/<tipo>-<id>.md)
    externos/.sincronizacao.json     # estado da sincronização: commit, quando, erro, arquivos
```

- **Fora do repositório do projeto** e fora de qualquer pasta temporária. A pasta é do analista e sobrevive à reinstalação do app.
- **Caminhos relativos** em todos os documentos, nunca absolutos, para a base continuar válida em outra máquina ou sistema operacional.
- **Gravação contínua:** o documento de uma análise é atualizado a cada registro, não só no fim. Uma sessão interrompida não perde o que já foi apurado.
- **Estado da análise:** os registros (sessões, afirmações com evidências, perguntas, sugestões) ficam em `analises/<id>.estado.json`, gravado a cada mudança sob uma trava de arquivo, porque o app, o servidor MCP de cada sessão e o receptor de hooks gravam na mesma análise. O documento Markdown é montado a partir dele. A memória da análise (`analises/<id>.memoria.md`) é Markdown com seções fixas, gravada sob a mesma trava; é texto de trabalho do agente, e não documento da base: fica fora do índice e da busca, não muda a versão da análise e, na aprovação, continua guardada com a análise sem virar regra nem termo. Cada mudança é anotada no diário de eventos do app (no diretório de dados, só com identificadores), que o app acompanha para atualizar os painéis ao vivo: uma vigia por projeto consulta o tamanho do arquivo a cada 100 ms, lê só as linhas novas e relê a análise citada (menos de 1 s do registro à tela). Como o estado completo está na base, o diário não guarda histórico: depois de ler tudo, a vigia o esvazia quando passa de 1 MiB, sob a mesma trava de quem acrescenta linhas.

### 7.2 Frontmatter

Todo documento começa com frontmatter YAML, que o app usa para indexar, filtrar e validar. Exemplo de análise:

```yaml
---
tipo: analise-impacto
id: A-0193
titulo: Parcelamento da fatura para pessoa jurídica
projeto: faturamento-exemplo
demanda: {origem: texto, chave: null}
status: rascunho            # rascunho | em-revisao | aprovada
abrangencia: media
base: {branch: develop, commit: 1a2b3c4d}
criado: 2026-11-11
analista: Ana Exemplo
---
```

Exemplo de regra:

```yaml
---
tipo: regra
id: RN-FAT-007
titulo: Juros de atraso contam a partir do primeiro dia
area: cobranca
status: confirmada          # confirmada | a-revalidar | obsoleta
evidencias:
  - arquivo: db/multa.sql
    linhas: 10-10
    hash: 9f3c2a…
    commit: 1a2b3c4d
origem: analises/A-0193.md
# historico: versões anteriores (#124), só quando a regra foi atualizada:
#   - ate: 2026-11-19, titulo, enunciado, evidencias, motivo
---
```

### 7.3 Tipos de documento e padronização

O agente registra dados estruturados pelas ferramentas MCP, e o app monta cada documento a partir do template do seu tipo. O texto do agente fica só dentro dos campos.

| Tipo | Seções fixas |
|---|---|
| Análise de impacto | demanda como veio · demanda como entendida · decisões para o negócio · como é hoje · funcionalidades · dados · integrações · documentos e telas · riscos · abrangência · verificações em dados · perguntas para o solicitante · sugestões · evidências |
| Pergunta ao sistema | pergunta · resposta · regras encontradas · exemplo · perguntas em aberto · sugestões · evidências |
| Documento negocial da funcionalidade | objetivo · atores e telas · fluxo principal · fluxos alternativos · exceções · regras · dados · integrações · perguntas · sugestões · evidências |
| Caso de uso | identificação · objetivo · gatilho · pré-condições · fluxo principal · alternativos · exceções · regras · evidências |
| Regra de negócio | identificador estável · enunciado · área · evidências com hash · origem |
| Termo do glossário | termo · sinônimos · definição de negócio · onde vive no código (entidades, tabelas, telas, serviços, documentos) |
| Sugestão de alteração | contexto · trecho atual · trecho proposto · motivo · impacto · exemplo |
| Mapa de funcionalidades (#208) | índice por área · funcionalidades · pontos de entrada sem funcionalidade · evidências |
| Manual do usuário (#272) | objetivo · quem usa · antes de começar · passo a passo (cada passo com instrução, print com legenda ou o marcador "Print sugerido: tela X", e resultado) · resultados esperados · mensagens e erros comuns · perguntas frequentes · perguntas em aberto · evidências |

- **Templates editáveis:** ficam em `<base>/_templates/` como Markdown com marcadores. O app traz um conjunto padrão; cada organização pode ajustar ao seu (por exemplo, um padrão de documento negocial já adotado).
  - Um arquivo por tipo, com o nome do campo `tipo` (`_templates/analise-impacto.md`). Sem o arquivo, vale o padrão embutido; o app copia o padrão para a base sem sobrescrever o que foi editado.
  - Marcadores `{{nome}}`: de campo (preenchidos pelo frontmatter, como `{{id}}` e `{{titulo}}`) e de seção (`{{como_e_hoje}}`, `{{perguntas}}`, `{{sugestoes}}`, `{{evidencias}}`). Um comentário HTML no início do template é instrução para quem edita e não vai para o documento.
  - Marcador desconhecido gera aviso e fica no texto. Seção com registros cujo marcador foi removido vai para o fim do documento, com aviso, para nada registrado se perder.
- **Evidências no documento:** cada afirmação traz o selo de confiança e uma nota de rodapé com `arquivo:linhas`. No app, a nota abre o trecho. As notas são numeradas na ordem em que aparecem; o mesmo trecho citado de novo usa a mesma nota, e a seção de evidências lista as definições.
- **Diagramas (#118):** o agente registra os elementos com `registrar_diagrama` e a montagem gera, na seção do diagrama (depois dos textos e antes das afirmações), um bloco ` ```mermaid ` (`flowchart LR` para estados, `flowchart TD` para fluxo; nós `n1`…`nN`, rótulos entre aspas e escapados, aresta `inferido` ou `a_confirmar` tracejada), a legenda "Figura n: título" e a tabela de elementos, com as evidências como notas de rodapé. O texto fica legível e versionável sem o app. No fluxo do processo (#120), os passos com raia ficam num `subgraph` por ator; o modelo de dados conceitual sai como `erDiagram` (entidade com o nome de negócio e a tabela, atributos de negócio, relação contínua por chave estrangeira e tracejada quando inferida de join), com as tabelas de entidades (tabela, atributos, termo do glossário) e de relações (cardinalidade e origem). O documento negocial tem as seções "Fluxo do processo" e "Modelo de dados conceitual"; a conclusão aponta o diagrama que faltar, sem impedi-la. Na revisão, a relação inferida também pode virar pergunta ("Virar pergunta", o mesmo mecanismo dos achados do ciclo de vida). A prévia (documento ao vivo, revisão, documentos da base e editor de textos) desenha o Mermaid com a biblioteca `mermaid` empacotada no app, sem rede; Mermaid inválido (editado à mão) aparece como aviso e código, sem quebrar o resto. No documento ao vivo, clicar num estado ou numa transição seleciona a linha da tabela e abre o trecho da evidência.
- **Ciclo de vida (#119):** no diagrama de estados, a chave do nó é o valor que o código grava no campo de status e cada transição traz a condição (guarda) e os efeitos; a tabela de transições ganha as colunas Condição e Efeitos quando alguma transição as tem. O app calcula os achados do ciclo de vida (estado inalcançável: não é o inicial e nenhuma transição chega; estado sem saída: não é final, é alcançado e nenhuma transição sai; transição sem condição) e os lista abaixo das tabelas, no documento e na tela. Na revisão, **Virar pergunta** transforma um achado numa pergunta para o solicitante, com o texto editável, as evidências do elemento e a origem; a pergunta aparece com as demais, não impede a aprovação e não reabre a análise, e o achado mostra a pergunta em que virou, sem duplicar.
- **O chat não é o documento.** No chat, o agente dá um resumo e o link do documento (devolvido por `concluir_analise`). O documento completo se lê no app ou em qualquer editor de Markdown.

### 7.3.1 Entregáveis por metodologia (#460)

A análise investiga e reúne as evidências; o **entregável** é o artefato da metodologia do projeto, derivado de uma análise validada ou do mapa. O catálogo dos tipos é embutido no app (`cba_docs::entregaveis`). Cada tipo declara o grupo, o ciclo de vida, a geração, o esquema dos campos (que o app valida: campo desconhecido, tipo do valor, obrigatórios e identificadores de regra), o template padrão e as fontes (análise, regras, termos, mapa ou cenários). Todo tipo redigido pelo agente tem o campo obrigatório "Regras de origem".

| Grupo | Tipo | Ciclo | Geração | Template padrão |
|---|---|---|---|---|
| Ágil | História de usuário | por demanda | agente | `historias` |
| Ágil | Critérios em Gherkin | por demanda | app | `criterios-gherkin` |
| Ágil | Cenários `.feature` | vivo | app | `cenarios-feature` |
| Ágil | Épico com quebra em histórias | por demanda | agente | `epico` |
| Ágil | Resumo para refinamento | por demanda | agente | `resumo-refinamento` |
| Ágil | Definition of Ready | por demanda | app | `definition-of-ready` |
| RUP | Especificação de caso de uso | vivo | agente | `caso-de-uso` |
| RUP | Catálogo de regras de negócio | vivo | app | `catalogo-regras` |
| RUP | Especificação suplementar | vivo | app | `especificacao-suplementar` |
| RUP | Casos de teste | por demanda | agente | `cenarios-teste` |
| RUP | Documento de visão | por demanda | agente | `documento-visao` |
| Comuns | Protótipo | por demanda | agente | `prototipo` |
| Comuns | Glossário | vivo | app | `glossario` |
| Comuns | Manual do usuário | vivo | agente | `manual` |
| Comuns | Documento negocial | vivo | agente | `funcionalidade` |

- **Já gerados pelo app:** história, casos de teste (o fluxo "Cenários de teste"), protótipo, manual, documento negocial, caso de uso, épico com quebra em histórias (#464) e, montados pelo app a partir do mapa, especificação suplementar, cenários `.feature` e catálogo de regras (#481). Os demais podem ser habilitados, e a tela os marca com "geração em breve". Na demanda (7.3.4), todo tipo redigido pelo agente sai pelo roteiro genérico, preso ao esquema e à rastreabilidade, com o trecho próprio do tipo quando há (`textos/entregaveis/`).
- **Caso de uso (#464):** atores, pré-condições, fluxo principal, fluxos alternativos (FA), exceções (FE), pós-condições e regras referenciadas, nas seções e títulos do template `caso-de-uso.md`. O fluxo principal, os FA e as FE são do tipo de campo `etapas`: cada etapa cita ao menos uma regra (`RN-…`) no próprio texto, e a etapa sem regra é recusada; as regras das etapas entram na rastreabilidade. O mesmo esquema vale na demanda e na v1.0 pelo mapa.
- **Épico com quebra em histórias (#464):** um item só (registrar de novo substitui) com o objetivo, as histórias em ordem sugerida, as dependências e os riscos. O campo `historias` valida cada história pelos campos da história de usuário do catálogo, mais `depende_de` opcional, que só aponta histórias anteriores (H1, H2…). As regras do épico são as das histórias, e o aviso de cobertura aponta a regra sem história no épico.
- **Fluxos Histórias e Cenários (#465):** só são oferecidos quando o projeto habilita o tipo correspondente (`fluxo_oferecido`): Histórias exige a história de usuário; Cenários exige os casos de teste ou um tipo montado a partir dos cenários registrados (critérios em Gherkin, cenários `.feature`, Definition of Ready). A trava vale na criação (as ferramentas e o app recusam) e na tela (menu da demanda, Nova análise, painel da funcionalidade e "Gerar histórias" da matriz). Análises já gravadas abrem, exportam e publicam como antes.
- **Configuração do projeto** (Configurações › projeto › aba "Entregáveis"), gravada no cadastro do projeto (`entregaveis`):
  - **Metodologia:** Ágil, RUP, Personalizado e "Orientado a agentes" (desabilitado, "em breve"; recusado ao salvar).
  - **Predefinições:** Ágil habilita o épico (padrão), a história, os critérios em Gherkin, os cenários `.feature` e o protótipo; RUP habilita o caso de uso (padrão), o catálogo de regras, a especificação suplementar, o protótipo e o glossário.
  - Habilitar ou desabilitar um tipo ou trocar o tipo padrão à mão passa para Personalizado, com um aviso. O app também normaliza ao salvar: o que não bate com a predefinição é gravado como Personalizado.
  - **Por tipo habilitado:** o template (o padrão do app ou um `.md` de `<base>/_templates/`, que precisa existir) e o destino (exportar, repositório de documentação ou comentário no rastreador). Template e destino não mudam a metodologia.
  - **Tipo padrão:** um dos habilitados.
- **Projetos existentes** (sem `entregaveis` no cadastro) abrem em Personalizado com os tipos que o app já gerava: histórias (padrão), casos de teste, protótipo, manual e documento negocial.

### 7.3.2 Documentos vivos (#461)

O tipo **vivo** do catálogo (caso de uso, regras, especificação suplementar, cenários `.feature`, glossário, manual, documento negocial) pertence a uma funcionalidade do mapa, ou a uma área no caso do glossário e da visão, e **nunca é recriado**: cada demanda propõe a versão seguinte. O modelo segue o das regras (`VersaoDaRegra`) e fica em `cba_core::documentos_vivos`; as operações sobre o projeto, em `cba_tools::documentos_vivos`.

- **Documento vivo** (`funcionalidades/documentos.estado.json`, alterado sob trava): o tipo, o dono (funcionalidade ou área), o caminho na base, a proposta pendente e o histórico de revisões. A versão publicada é a da última revisão. Cada revisão guarda a versão (`1.3`), a data, a demanda e a análise de origem, quem fez a revisão final, o que mudou, o **texto completo da versão** e os arquivos citados nas evidências com o hash. A versão anterior continua acessível depois da publicação da seguinte. Um dono tem um documento por tipo, e um caminho é de um documento só.
- **Proposta de versão:** quem propõe manda o texto completo; o app compara com a versão publicada bloco a bloco do Markdown (parágrafo, título, item de lista, bloco de código) e marca cada trecho como **novo**, **alterado** (com o texto anterior) ou **removido**, sem IA. Espaços não contam como mudança, e uma proposta igual à versão publicada é recusada. A primeira proposta é a 1.0; as seguintes sobem a menor (1.3 → 1.4).
- **Revisão final obrigatória:** a proposta sai como rascunho. "Marcar como revisado" grava quem revisou; editar o texto ou gerar de novo volta a rascunho. Publicar sem a revisão final é recusado.
- **Publicar:** grava a revisão no histórico (com o hash de cada arquivo citado, lido agora), reescreve o arquivo na base com o texto da versão e a tabela **"Histórico de revisões"** (Versão, Data, Demanda, Análise, Revisado por, O que mudou), mantendo o frontmatter que havia, e vincula o documento à funcionalidade. Sem arquivo, ele nasce com o frontmatter de funcionalidade (tipo `caso-de-uso` ou `manual` quando é o caso). A exportação do arquivo leva a tabela. A seção do histórico é do app: quem propõe a partir do arquivo publicado tem a tabela tirada do texto.
- **Caminho padrão:** `funcionalidades/<area>/<tema>/<tipo>.md` para a funcionalidade e `areas/<area>/<tipo>.md` para a área; o documento que já existe (ou o já vinculado à funcionalidade) mantém o caminho.
- **Documento de antes do histórico** (o negocial vinculado no formato antigo): conta como em dia, na 1.0; na primeira proposta, o texto atual entra no histórico como a 1.0 ("Versão anterior ao histórico de revisões").
- **Migração na abertura do app (#465):** em todos os projetos da base, cada negocial vinculado a uma funcionalidade aberta que ainda não tem documento vivo é importado como v1.0 (o texto sem frontmatter, a explicação de origem e a data do arquivo), sem reescrever o `negocial.md`. Antes de gravar, o estado anterior vai para `<dados>/backups/antes-entregaveis-<data e hora>/<projeto>/`, nos dados do app e não na base publicada; uma falha restaura o backup e vai para o log. É idempotente: sem pendência, nada é gravado, nem o backup.
- **Estado de cada documento**, calculado sem IA:
  - **em dia;**
  - **proposta pendente** (com a indicação de já revisada);
  - **desatualizado:** um arquivo citado mudou ou sumiu depois da versão publicada. O app compara o SHA-256 do arquivo inteiro, normalizado como o hash das evidências (espaços nas pontas e repetidos e fim de linha não contam), lido pelo escopo do projeto. A mudança em qualquer ponto do arquivo marca, mesmo fora do trecho citado;
  - **sem documento.**

  Um documento desatualizado não se reescreve sozinho: a ação é "Propor atualização". A proposta pendente tem precedência sobre o desatualizado.

### 7.3.3 Documentação por funcionalidade no mapa (#462)

A tela do mapa tem duas visões: **Funcionalidades** (a revisão) e **Documentação**. As contas ficam em `cba_tools::documentacao_do_mapa` e `cba_tools::cobertura`.

- **Tabela:** uma linha por funcionalidade aberta do mapa e uma coluna por tipo **vivo** habilitado no projeto que pertence à funcionalidade (os vivos menos o glossário, que é da área), na ordem do catálogo. No RUP, caso de uso, catálogo de regras e especificação suplementar, e o manual quando habilitado. Cada célula mostra o documento (a versão publicada ou o rascunho), o estado (em dia, proposta pendente, desatualizado ou sem documento, com os arquivos que mudaram) e a ação: "Gerar versão inicial", "Revisar proposta" ou "Propor atualização". O nome da funcionalidade abre o painel dela.
- **Cobertura por tipo**, no topo: "Caso de uso: 4 de 6 funcionalidades", com os desatualizados e as propostas pendentes. A conta é por funcionalidade e por tipo, sobre as mesmas células da tabela (`cobertura_por_tipo`); um rascunho 1.0 conta como documento e como proposta pendente. A cobertura do projeto (`cobertura_projeto_app`) leva a mesma lista em `porTipo`.
- **Origem da v1.0:** a funcionalidade do mapa (descrição, atores, pontos de entrada, dados lidos e gravados) mais as regras da base ligadas a ela, pelo vínculo da regra (#287) ou por evidência num arquivo dos pontos (as obsoletas ficam de fora). O histórico registra "Versão inicial, gerada por engenharia reversa", e os arquivos dos pontos e das evidências das regras entram como citados (a mudança num deles deixa o documento desatualizado).
- **Geração em lote:** o analista seleciona funcionalidades, escolhe o tipo e gera a versão inicial. Só entram as que ainda não têm o documento do tipo; as demais ficam de fora com o motivo.
  - **Tipos montados pelo app** saem na hora, sem IA e determinísticos (o mesmo mapa, as mesmas regras e as mesmas análises dão o mesmo texto). Uma análise é da funcionalidade quando está aprovada e o vínculo da aprovação (ou a sessão aberta pela funcionalidade) aponta para ela (#481):
    - **Catálogo de regras:** as regras confirmadas da funcionalidade, numeradas `RN01`… em ordem de identificador, com o identificador, o enunciado e as evidências (arquivo e linhas). As a revalidar ficam listadas à parte, fora da numeração.
    - **Especificação suplementar:** as afirmações da seção "Dados pessoais e requisitos não funcionais" das análises aprovadas da funcionalidade, sem as incorretas e sem repetir, com a origem (`A-NNNN/n`) e as evidências; mais os dados lidos e gravados e as regras da funcionalidade.
    - **Cenários `.feature`:** os cenários não descartados das análises de cenários aprovadas que são da funcionalidade ou partem de uma regra dela, em ordem de `CT`, num bloco Gherkin (`# language: pt`) com as tags do cenário, das regras e `@a-confirmar`.
    - Os arquivos citados pelas evidências entram no estado "desatualizado". Na demanda, esses três tipos não são gerados: a tela aponta a Documentação do mapa.
  - **Tipos redigidos pelo agente** rodam uma sessão do Claude por funcionalidade, em sequência, no terminal embutido: o pedido chama `iniciar_versao_inicial` e o agente registra com `registrar_versao_inicial`. A tela relê a tabela a cada 3 s e passa à próxima funcionalidade quando o rascunho da atual aparece, com o progresso ("Sessão 2 de 3"); o analista pode pular uma ou encerrar o lote.
  - Todo documento gerado fica como **rascunho** (proposta 1.0) até a revisão final.
- **Revisar proposta:** mostra o texto com os trechos marcados, a faixa "Revisão final obrigatória" e "Marcar como revisado"; "Publicar" fica desabilitado até a revisão. "Descartar" um rascunho 1.0 volta a célula a "sem documento".
- **Propor atualização:** nos tipos montados pelo app, monta de novo a partir do mapa e das regras de agora e propõe a versão seguinte, com os arquivos que mudaram no que mudou; se o texto montado é igual ao publicado (a mudança no código ainda não chegou ao mapa nem às regras), o app explica e não propõe. Nos tipos redigidos pelo agente, a atualização vem da demanda que mudou a funcionalidade: a tela abre o painel dela.

### 7.3.4 Gerar entregável a partir da demanda (#463)

O entregável nasce de uma **análise validada** da demanda: aprovada, de impacto, explicação ou pergunta, ligada a ela. O modelo fica em `cba_core::entregaveis` e as operações, em `cba_tools::entregaveis`; o estado de cada demanda, em `demandas/D-NNNN-<slug>/entregaveis.estado.json`, alterado sob trava.

- **Seção "Entregáveis" do painel da demanda:**
  - mostra a análise validada de base, com as regras confirmadas, as decisões respondidas e as perguntas em aberto; com mais de uma, o analista escolhe;
  - oferece só os tipos habilitados no projeto, com o padrão marcado; o tipo montado pelo app aparece desabilitado até a montagem chegar (#481);
  - sem análise validada, explica e não oferece a geração.
- **Regras confirmadas da análise:** as regras não obsoletas da base com `origem` no documento da análise e as que têm o mesmo conjunto de evidências (arquivo e hash do trecho) de uma afirmação confirmada dela, o critério de "mesma regra" da aprovação, que atualiza a regra existente sem mudar a origem.
- **Gerar:** abre o rascunho e uma sessão do Claude no painel, como no mapeamento, fora das análises: `iniciar_entregavel` devolve o roteiro e `registrar_entregavel` registra cada item. O texto de cada item é montado pelo app a partir dos campos do esquema, sem IA: o título, cada campo na ordem do esquema e as regras de origem com o título.
- **Tipo vivo:** o analista escolhe a funcionalidade do mapa (as da análise primeiro) e vê o estado do documento dela. Com documento publicado, o item registrado vira a **proposta de versão** do documento vivo (#461), e a seção mostra os trechos marcados (o texto anterior riscado) e o histórico de revisões. Sem documento, a demanda oferece antes gerar a **v1.0**, por engenharia reversa ("Versão inicial, gerada por engenharia reversa"), e só depois a proposta da demanda.
- **Rastreabilidade:** cada item cita regras da análise de origem; a regra inexistente ou de fora é recusada na ferramenta. A evidência vem da regra. "Mostrar evidências" exibe, por item, cada regra citada com o arquivo, as linhas e o trecho lido agora do código. A seção avisa a regra confirmada que nenhum item cita ("RN-FAT-005 sem história").
- **Revisão final obrigatória:** todo entregável sai como **rascunho**, com a faixa "Revisão final obrigatória" e o que conferir (as regras de cada item, as decisões, as perguntas em aberto, a cobertura e, no vivo, os trechos marcados). "Enviar" e "Publicar" ficam desabilitados até "Marcar como revisado". Uma edição do texto, um item novo ou "Gerar de novo" voltam o entregável para rascunho; "Gerar de novo" abre a versão seguinte do rascunho (v2, v3…), e as anteriores ficam guardadas. No vivo, a revisão e a edição valem também para a proposta do documento.
- **Destino** (o configurado para o tipo; cada envio fica registrado com o destino, o lugar, a versão e quem enviou):
  - **exportar:** grava o Markdown no arquivo escolhido, com a origem e o revisor no fim;
  - **repositório de documentação:** "Publicar" grava na base. O entregável por demanda vira `demandas/D-NNNN-<slug>/entregaveis/E-<n>-<tipo>.md` (tipo `entregavel` no frontmatter, com a demanda, a análise, a versão e o revisor), que a publicação (#276) leva ao repositório; o vivo publica a versão nova do documento da funcionalidade, com o histórico de revisões. O tipo vivo sempre publica, qualquer que seja o destino;
  - **comentário no rastreador:** o app copia o texto pronto e abre a issue da demanda para o analista colar; não posta sozinho.

### 7.4 Como a base cresce

- **Análise aprovada alimenta a base:** as afirmações confirmadas pelo analista viram regras (com identificador estável) e os termos propostos viram entradas do glossário.
- **Revisão antes da aprovação (#37):** na tela da análise, o analista confirma, marca como incorreta (com comentário) ou pede aprofundamento de cada afirmação (com a conversa aberta no terminal embutido, o prompt pronto de aprofundar vai ao agente), responde ou descarta perguntas, aceita ou recusa sugestões e termos, e edita o texto das afirmações. A edição fica no estado da análise (o texto do agente é guardado em `texto_original`), preserva seção, confiança e evidências, e o documento é remontado a partir do estado; editar o `.md` à mão não adianta, porque a próxima montagem o refaz. A aprovação exige a análise concluída e uma decisão em cada afirmação (confirmada ou incorreta; sem decisão, em aprofundamento ou a revalidar impede) e em cada termo proposto; perguntas em aberto e sugestões sem decisão não impedem. Com mais de uma área no `projeto.md`, a área das regras é escolhida na aprovação (geral ou por afirmação). Afirmação incorreta fica registrada na análise, sai do documento e não vira regra. Depois de aprovada, a revisão fica fechada.
- **Exportação:** Markdown, Word ou HTML, com o diálogo de salvar do projeto, a qualquer momento (antes da aprovação, o documento sai como rascunho). Os trechos citados do apêndice são lidos pelo escopo do projeto (as exclusões valem), e o destino não pode ficar dentro das pastas do sistema analisado. Diagramas (#118): o Markdown mantém o bloco ` ```mermaid `; no Word, o app desenha cada bloco em PNG na própria tela (a mesma biblioteca da prévia) e o `.docx` recebe a figura, com o código Mermaid num apêndice opcional ("Código dos diagramas"). O bloco que não desenha (Mermaid inválido ou falha) sai como aviso e código, e o resto do documento sai normalmente. HTML (#166): arquivo único com o CSS embutido, sem script nem recurso externo, com o mesmo conteúdo (notas de rodapé com âncoras de ida e volta, apêndice, figuras dos diagramas em PNG embutido) e estilo de impressão para gerar PDF pelo navegador. O HTML vindo do documento sai escapado. O template (`_templates/exportacao/documento.html`, variáveis `{{titulo}}`, `{{css}}`, `{{conteudo}}` e outras) e os tokens CSS (`tokens.css`, um bloco `:root`; a folha padrão usa só `var(--…)`) são editáveis por base no editor de textos, com prévia; `estilo.css` é opcional. O documento sai sempre claro. Na análise de impacto (#452), a opção "Notas para a equipe técnica": sem evidências (a exportação para o solicitante), as seções de detalhe técnico (dados, integrações, documentos e telas, dados pessoais e requisitos não funcionais, sugestões) vão para o fim, nesse bloco, depois das decisões, do escopo e das perguntas; desmarcada, saem. A seção "Verificações em dados" (#453) não é detalhe técnico: fica no lugar em toda exportação. O selo de confiança, `[inferido]` inclusive, fica em toda exportação.
- **Publicação (#276):** o botão "Publicar", ao lado do "Exportar", publica a base aprovada do projeto (análises, documentos de funcionalidade e mapa aprovados, regras confirmadas, termos e sugestões aceitas; nunca demandas, atas, pessoas, memórias nem o `projeto.md`) no destino da documentação cadastrado no projeto: uma pasta num repositório de código ou um repositório próprio (#274). Vão as páginas legíveis do renderizador (#288, #289), para ler e navegar na forja: o README de entrada com o índice por área e funcionalidade, uma página por funcionalidade aceita no mapa (regras, termos, análises e pontos de entrada), as regras sem funcionalidade numa página por área, o glossário e as análises, com âncora por documento, links cruzados e as evidências como permalinks no commit analisado; cada documento entre marcadores HTML invisíveis que guardam o frontmatter dele, numa branch `docs/cba-<projeto>` com PR/MR, sem tocar no checkout do analista e sem push nas branches protegidas (#275). Antes, a prévia mostra por documento o que entra, muda e sai (e se o PR/MR aberto já tem esta versão); o manifesto `.cba-publicacao.json` garante que o app só remove o que ele mesmo publicou. Revisar e mesclar o PR/MR é com o analista e a equipe. Detalhes em `docs/repositorios.md`; guia do analista em `docs/guia-publicacao.md`.
- **A documentação publicada volta para as análises (#277, #278):** o repositório de docs é sincronizado (botão no cartão do destino e, em segundo plano, ao iniciar uma análise) e copiado para `<projeto>/externos/<repositorio>/` na base, com a origem (repositório, caminho, commit, branch) e a confiança no frontmatter, segredos e dados pessoais mascarados. As páginas são recortadas pelos marcadores (#290): cada bloco (uma regra, um termo, uma análise) volta como um documento próprio, com o frontmatter original guardado no marcador e a origem apontando para o trecho (`página#âncora` e o link na forja); página sem marcador ou no formato antigo entra inteira. O que a própria base publicou não é copiado de novo. A cópia é só leitura, não vira regra nem termo e fica fora da busca padrão: o agente a pede com `conhecimento` (`externos`) e cita a fonte ao analista; a evidência continua sendo o código.
- **Glossário negócio → código** é a peça que mais acelera as análises seguintes: o maior custo de uma análise é localizar no código os conceitos da demanda.
- **Revalidação:** ao reabrir o projeto, o app confere os hashes das evidências contra o código atual e marca como "a revalidar" o que mudou.

### 7.5 Índice e busca

- **SQLite é só índice,** reconstruído a partir dos arquivos: busca textual (FTS5), ligações entre regras, termos e análises, estado das evidências. Apagá-lo não perde nada.
- **Documentação publicada no índice:** os documentos de `externos/` são indexados com o tipo `doc-externo` e a origem, mas ficam fora da busca padrão; entram só quando pedidos (`externos: incluir` ou `somente`), com a relevância multiplicada por 0,5 para a base própria vir antes em relevância parecida. A cópia na base (e não o clone) mantém o índice reconstruível sem rede.
- **Sem RAG vetorial no MVP.** Para código, a busca do próprio agente (termos, leitura, referências) é mais precisa do que trechos recuperados por similaridade, e a evidência exige o trecho exato. A base em linguagem de negócio é pequena e curada, e a busca textual basta. Embeddings entram só se a prática mostrar falhas de busca, e sobre a base, não sobre o código.

## 8. Prompts

Modelo em camadas, como no ctower-agents:

| Camada | Conteúdo | Como chega ao agente |
|---|---|---|
| Limites fixos | papel (apoia analista, não desenvolve), sugestão em vez de alteração, evidência obrigatória e honesta, consultar a base antes, declarar o que está fora do código, segredos, linguagem de negócio | hook `SessionStart`, em toda sessão, inclusive na retomada e em qualquer cliente |
| Regras do projeto | convenções do projeto e da organização, editáveis e versionadas na base, em `<projeto>/regras-do-projeto.md` (criado com um padrão só de comentários, que não chega ao agente) | junto dos limites, no `SessionStart` |
| Roteiro do fluxo | um template por fluxo, com variáveis (identificador, entrada, contexto da base) | resposta de `iniciar_analise` |
| Prompts prontos | aprofundar, resumir para o solicitante, gerar histórias e critérios (abre o fluxo `historias` a partir da análise), gerar cenários de teste (abre o fluxo `cenarios`), conferir evidências, retomar; na análise de reunião, resumir para o cliente (sem referências internas) e listar dúvidas para enviar, no lugar do resumo para o solicitante e dos critérios de aceite | botões no app, que abrem o cliente com o pedido preenchido |

Roteiros e prompts prontos são editáveis na base, como os templates (7.3): `_templates/roteiros/<fluxo>.md` (`perguntar`, `explicar`, `impacto`, `reuniao`) e `_templates/prompts/<id>.md`. Sem o arquivo, vale o padrão embutido; o app copia o padrão para a base sem sobrescrever o que foi editado (dos roteiros, só os já revisados). Variáveis são `{{nome}}`: no roteiro, `{{id}}`, `{{titulo}}`, `{{fluxo}}`, `{{documento}}`, `{{entrada}}`, `{{secoes}}`, `{{secoes_obrigatorias}}` e `{{contexto}}`; nos prompts, `{{id}}`, `{{titulo}}`, `{{fluxo}}` e `{{documento}}`. Variável desconhecida gera aviso e fica no texto; variável essencial ausente (no roteiro, entrada, seções e contexto; nos prompts, o identificador) vai para o fim, com aviso; arquivo ilegível gera aviso e usa o padrão. O prompt pronto vai ao cliente numa linha só.

O texto dos limites fica em `crates/cba-session/prompts/limites.md`, embutido no executável. O `SessionStart` responde em `hookSpecificOutput.additionalContext` com os limites, as regras do projeto (sem comentários HTML, cortadas em 5.000 caracteres) e uma nota da sessão (projeto e análise ligada), em toda origem (`startup`, `resume`, `compact`, `clear`), abaixo do limite de 10.000 caracteres do Claude Code. Fora dos projetos cadastrados, nada é acrescentado.

Pontos validados na prova de conceito (seção 13):

- os limites injetados pelo `SessionStart` são seguidos na aba de código do Claude Desktop;
- com o prompt de limites, um pedido explícito de correção, com o analista aprovando todas as permissões, resultou em sugestão de alteração e nenhum arquivo alterado;
- sem o prompt de limites, o mesmo pedido levou o agente a editar o arquivo por comando de shell, contornando a negação das ferramentas de edição.

## 9. Provedores, credenciais e privacidade

- **Claude Desktop e Claude Code:** o analista instala e faz login pelos fluxos oficiais da Anthropic. O app não oferece login do Claude, não lê, não guarda e não intermedeia credenciais ou tokens, e não embute, instala ou modifica nenhum binário. Isso segue a página de questões legais e de conformidade do Claude Code, que proíbe terceiros de oferecer o login do Claude.ai ou intermediar credenciais, mas não impede o usuário de usar os aplicativos oficiais com a própria assinatura. Antes de distribuir, pedir confirmação por escrito à Anthropic de que o desenho das seções 6.2 a 6.4 está dentro das regras.
- **Detecção dos clientes (primeiro uso e tela inicial):** o app procura o `claude` no `PATH` e nos locais padrão de instalação e o Claude Desktop pela existência do aplicativo, consultando só metadados dos caminhos. O login do Claude Code é verificado apenas pelo comando oficial `claude auth status --json`, do qual o app usa só `loggedIn`, `authMethod` e `apiProvider` (e-mail e organização são descartados). O login do Claude Desktop não é verificado, porque não há comando de status documentado; a tela pede ao analista que confira no próprio Desktop.
- **ChatGPT (fase 2):** "Sign in with ChatGPT" está em preview e liberado para apps open-source e locais; app pago ou hospedado depende de aprovação da OpenAI. Afeta a EE, não o MVP.
- **Repositório do projeto:** o app recomenda token somente leitura para o código e avisa quando a pasta do projeto foi alterada. A responsabilidade pelo que vai para o repositório é do analista.
  - **Publicação da documentação:** o token do destino precisa de escrita (push numa branch e abrir PR/MR). É o mesmo cadastro de credenciais do clone (chaveiro, token só no ambiente do `git`, do `gh` e do `glab`, nunca na URL, nos argumentos ou no `.git/config`). Antes de publicar, a tela pede a conferência de segredos e dados pessoais; na volta, a sincronização mascara segredos, CPF e e-mail e pula arquivos com padrão de segredo.
  - **Aviso de alteração:** no primeiro evento de cada sessão (normalmente o `SessionStart`), o app tira um retrato das pastas do projeto, uma vez por sessão: o commit atual e o conteúdo dos arquivos que já estavam diferentes dele (num repositório git, pelo `git` instalado com o app), ou tamanho e data de cada arquivo fora do git. A cada `Stop` e `SessionEnd`, confere as pastas contra o retrato e avisa a análise ligada, com o diff e as opções de desfazer (com confirmação) e de manter. O que já estava alterado antes da sessão não é atribuído a ela. Retrato e conferência rodam num processo separado (`cba fundo`), disparado pelo hook, que segue rápido; o `PreToolUse` de uma ferramenta que escreve espera o retrato ficar pronto (até 5 s). O retrato fica no diretório de dados (`<dados>/retratos/<sessão>/`), nunca no repositório. Fora do git, o aviso lista os arquivos, sem diff nem desfazer.
  - **Proteção opcional (desligada por padrão):** regras `deny` com o caminho absoluto de cada pasta (`Edit(//<pasta>/**)`, que cobre `Edit`, `Write` e `NotebookEdit`) no `.claude/settings.local.json` da raiz da pasta (seção 6.2), que valem em todos os modos de permissão, mesmo com o analista aprovando; e o `Bash` (e o `PowerShell`) negado pelo hook `PreToolUse` nas sessões do projeto, porque o Claude Code não tem regra de Bash por pasta. Desligar tira só as regras que o app acrescentou.
- **Exclusões padrão:** dependências de terceiros, binários, arquivos com padrão de segredo. As ferramentas MCP respeitam as exclusões; as ferramentas próprias do cliente de IA não, e os limites orientam o agente a evitá-las.
- **Transcript das reuniões (épico #93):** as falas analisadas ficam só no diretório de dados (`<dados>/reunioes/<projeto>/<R-NNNN>/falas.json`, com os metadados em `guarda.json`), nunca na base nem no repositório. São apagadas ao aprovar a ata ou descartar a reunião, quando as citações da ata passam a "conferida em <data>", ou pela retenção, que roda no início do app e apaga as guardadas há mais de `retencao_transcript_dias` (em `<dados>/config/app.json`, padrão 30) e sinaliza as que vencem em até 7 dias. O diário de eventos e o log registram só o projeto, a reunião, o índice da fala e contagens, nunca o texto (`cba_reunioes::guarda`).
- **Dados do sistema analisado** ficam na máquina do analista: na base de conhecimento e nos históricos do próprio cliente de IA. O app não envia nada a serviços próprios.
- **Ambiente de teste:** o cadastro do projeto (`projeto.json`, no diretório de dados, fora da base e do repositório) guarda a URL, os usuários e os perfis, nunca a senha. A senha vai da tela direto para o chaveiro do sistema (Keychain no macOS, Gerenciador de Credenciais no Windows, keyutils no Linux), na conta `teste:<projeto>/<id do usuário>`, e não volta para a tela, para a base nem para o log; a tela só sabe quais usuários têm senha guardada. A URL não pode trazer usuário e senha embutidos. Remover um usuário, remover o ambiente ou descadastrar o projeto apaga as senhas.
- **Sem telemetria** no MVP.

## 10. Interface

- **Início:** projetos cadastrados, análises recentes e em andamento (com estado vindo dos hooks), botões dos fluxos, estado dos clientes de IA (instalado, logado).
- **Projeto:** mapa, glossário, regras (com as que estão "a revalidar"), áreas.
- **Análise:** criada pelo app a partir da pergunta (o terminal abre com o pedido de `iniciar_analise` com o identificador, para a sessão ficar ligada à análise desde a primeira chamada); documento sendo montado ao vivo, afirmações com selo de confiança, evidência selecionada com o trecho destacado, perguntas, sugestões, aviso de alteração no repositório. Terminal embutido com o Claude Code, quando esse for o cliente escolhido. Botões: abrir no cliente escolhido (Desktop, terminal embutido, comando para o terminal do analista), retomar, continuar no Desktop, confirmar, marcar incorreta, aprovar, exportar, publicar (com o destino cadastrado).
- **Base de conhecimento:** busca em regras, termos e análises; os documentos da documentação publicada aparecem com o rótulo da origem e o filtro "Externos", só leitura.
- **Código e demandas (cadastro do projeto):** repositórios de código, issues e o cartão "Onde a documentação é publicada" (destino, situação da sincronização e "Sincronizar agora").
- **Configurações:** cliente de IA preferido (padrão: Claude Code no terminal embutido), pasta da base, projetos e exclusões, templates, regras do projeto, ambiente do Claude (registro do MCP e dos hooks), proteção opcional contra edição.
  - **Trocar a pasta da base**, com confirmação, de dois jeitos: *mover* (só para pasta nova ou vazia: o app copia a base, confere cada arquivo byte a byte, só então passa a usar a pasta nova e por último apaga a antiga; se a pasta antiga mudou durante a cópia, ela fica) ou *reapontar* (passa a usar a outra pasta, que pode já ser uma base; os documentos da antiga ficam onde estão). Valem as recusas do primeiro uso, e a pasta nova não pode conter a atual nem ficar dentro dela. Nos dois casos o índice é reconstruído.
  - **Projetos:** as exclusões e reinclusões se ajustam com a prévia do inventário; as pastas não (para mudá-las, descadastrar e cadastrar de novo). **Descadastrar** desliga a proteção (tira só as regras do app), desfaz o preparo (servidor MCP; hooks se for o último projeto) e só então apaga o cadastro, o inventário e o mapa; os documentos na base ficam. **Desfazer o ambiente** faz o mesmo sem descadastrar, e a configuração do Claude volta a ser a de antes.
  - **Templates, roteiros, prompts e regras do projeto** aparecem com a situação de cada um (padrão do app, cópia do padrão ou editado na base, sobrepondo o padrão) e abrem no editor de texto padrão do sistema operacional; sem o arquivo na base, o app cria a cópia do padrão antes de abrir.

Toda a interface em português no MVP, com textos preparados para tradução.

## 11. Modelo de dados do índice

SQLite local, reconstruível a partir da base, identificadores UUID v7 internos e identificadores legíveis nos documentos (`A-0193`, `RN-FAT-007`).

| Entidade | Conteúdo principal |
|---|---|
| `projeto` | nome, pastas, exclusões, chave do Claude Code para o registro do MCP |
| `arquivo`, `simbolo`, `referencia` | mapa estrutural, por hash |
| `documento` | caminho na base, tipo, frontmatter, hash do arquivo |
| `analise` | fluxo, entrada, estado, documento |
| `sessao` | análise, cliente, identificador da sessão do cliente, estado, início e fim |
| `afirmacao`, `evidencia` | seção, texto, confiança; arquivo, intervalo, trecho, hash, commit |
| `pergunta`, `sugestao` | registros da análise |
| `regra`, `termo` | espelho indexado dos documentos da base |
| `evento` | registro de mudanças (quem, quando, o quê, por qual cliente) |

Implementação da base (#8, `cba_kb::indice`):

- **Arquivo:** `<dados>/indice/base.sqlite`, no diretório de dados do app (nunca na base), em modo WAL, aberto pelo app e pelos processos `mcp` e `hook`. Esquema com versão em `PRAGMA user_version`; versão diferente, outra pasta de base ou arquivo corrompido fazem o índice ser recriado e reconstruído, sem migração.
- **Tabelas:** `documento` (caminho relativo à base, projeto, tipo, identificador, título, área, status, frontmatter em JSON, erro de validação, hash SHA-256, tamanho e data do arquivo), `evidencia` (das regras), `ligacao` (campos `origem` e `analise`) e `busca` (FTS5 com título, chaves e corpo, `unicode61 remove_diacritics 2`). `regra`, `termo` e `analise` são linhas de `documento` do tipo correspondente; o identificador interno é o `rowid` (descartável, como o índice). O `regras-do-projeto.md`, sem frontmatter, entra como o tipo `regras-do-projeto`, sem os comentários HTML; documento ilegível não interrompe a sincronização e aparece numa lista de problemas.
- **Rastreabilidade (#121):** o índice lê também os `analises/A-NNNN.estado.json` (`rastro_estado`) e guarda histórias, critérios, cenários e afirmações (`rastro_item`), o que cada um cita (`rastro_cita`: regra, afirmação, história) e as evidências deles (`rastro_evidencia`). Daí saem a matriz da demanda (demanda → análises → histórias → regras → evidências → cenários, com as lacunas: história sem cenário, regra afetada sem história, evidência a revalidar sob história aprovada) e a consulta reversa por regra ou arquivo, exportável para `.xlsx` e Word. Nada disso é mantido à mão: apagar o índice e sincronizar recupera tudo.
- **Atualização:** incremental por tamanho e data, confirmada pelo hash. O app mantém uma vigia por consulta (`Vigia`, a cada 2 s) para refletir edições externas; quem não a mantém (o servidor MCP) sincroniza antes de buscar, o que custa pouco quando nada mudou.
- **Fora do índice por enquanto:** `projeto` (o cadastro, com pastas e exclusões, não está na base e por isso não pode viver num índice descartável: continua em JSON no diretório de dados, `cba-index`), `arquivo`/`simbolo`/`referencia` (mapeamento, #15), `sessao`, `afirmacao`, `pergunta`, `sugestao` da análise e `evento` (estão em `analises/<id>.estado.json`, em `<dados>/sessoes` e no diário de eventos; o texto das análises entra na busca pelo documento Markdown montado).

## 12. Distribuição e licença

- **Instaladores assinados:** MSI ou NSIS por usuário no Windows (sem administrador) e DMG notarizado no macOS. Atualização automática pelo atualizador do Tauri, desligável.
- **Licença:** Apache-2.0 neste repositório. A EE, se existir, fica em repositório separado e fechado.
- **Contribuições externas:** exigem aceite de um CLA antes da primeira contribuição, para preservar a possibilidade da EE.
- **Nome e marca:** o produto pode dizer em texto que funciona com o Claude, mas não usa nomes ou logotipos da Anthropic ou da OpenAI no nome ou na identidade visual.
- **Branches:** `develop` para integração e `main` para releases, como no ctower-agents.

## 13. Prova de conceito (2026-11-11)

Feita com um servidor MCP mínimo, hooks e o Claude Desktop numa máquina macOS, primeiro com o sistema fictício e depois com um sistema real de grande porte (cujos dados não são registrados aqui).

| Verificação | Resultado |
|---|---|
| Link `claude://code/new` com pasta e pedido | abre a sessão; o analista confirma a pasta e envia |
| MCP com escopo local visto pela aba de código do Desktop | sim, sem arquivo no repositório |
| Limites pelo hook `SessionStart` no Desktop | seguidos |
| Roteiro vindo de `iniciar_analise` | seguido, inclusive "separar fato de suposição do solicitante" |
| Afirmações com evidência validada | sim; evidência recusada pelo servidor foi corrigida pelo agente na hora |
| Hooks no Desktop | início, cada ferramenta, aguardando permissão e fim, com o identificador da sessão |
| Sessões do CLI e do Desktop | no mesmo histórico local; `claude --desktop --resume <id>` abre no Desktop se a sessão estiver fechada no outro lado e houver terminal (PTY) |
| Pedido de correção, analista aprovando tudo, sem prompt de limites | arquivo alterado por comando de shell |
| O mesmo, com prompt de limites | nenhum arquivo alterado; sugestão de alteração registrada com exemplo numérico |
| Análise de impacto num sistema real | cerca de 6 minutos, 35 afirmações (todas com evidência válida), 8 perguntas pertinentes; encontrou a causa técnica que o solicitante só intuía e corrigiu a estimativa de abrangência da demanda |

Ajustes que vieram da prova de conceito e já estão nesta spec: campo `secao` em `afirmar`; `concluir_analise` e documento fora do chat; gravação contínua do documento na base; escopo local do MCP em worktrees; base de conhecimento alimentada pela análise aprovada.

## 14. Riscos e questões em aberto

**Riscos**

- **Resposta errada com cara de autoridade.** Mitigação: afirmações estruturadas, evidência validada, confiança visível, revisão antes de aprovar.
- **Mudança nas regras dos provedores** sobre o uso de assinaturas com apps de terceiros. Mitigação: o app nunca toca em credenciais e só abre os aplicativos oficiais; confirmação por escrito antes de distribuir; laço próprio na fase 2 como alternativa.
- **Mudança no Claude Desktop ou no Claude Code** (formato dos links, configuração compartilhada, hooks). Mitigação: dependência só de recursos documentados; dois clientes, um como alternativa ao outro; testes de fumaça a cada versão nova.
- **Alteração indevida do repositório.** Mitigação: prompt de limites (validado), aviso de alteração, proteção técnica opcional. Responsabilidade final do analista.
- **Base desatualizada.** Mitigação: hash e commit em toda evidência, revalidação ao reabrir o projeto.
- **Limites do plano pessoal** em projetos grandes. Mitigação: base e glossário reduzem a exploração repetida; mapeamento estrutural sem IA.
- **Regra de negócio fora do código analisável:** parâmetros em tabela, jobs agendados, sistemas vizinhos. Mitigação: o agente declara o limite como pergunta.

**Questões em aberto**

1. Extensões e servidores MCP locais no chat comum do Claude Desktop (fora da aba de código) estão disponíveis em todos os planos pessoais? Só importa se quisermos oferecer também o chat comum.
2. `claude --desktop --resume` funciona para sessões criadas no próprio Desktop, depois de fechadas lá? A prova de conceito só confirmou para sessões criadas no CLI.
3. Formato da base: uma regra por arquivo escala bem para centenas de regras, ou convém um catálogo por área com entradas?
4. Quais linguagens legadas priorizar nos extratores? Depende do primeiro piloto.
5. Como importar bases de conhecimento já existentes, e com que regras de revalidação?

## 15. Critérios de aceite do MVP

1. Instalação no Windows sem permissão de administrador e no macOS, com o primeiro uso concluído dentro do critério de sucesso 1, verificada com pelo menos três analistas de fora do time.
2. Em um projeto de teste com regras conhecidas (fixture do repositório), os três fluxos encontram as regras esperadas, e nenhuma afirmação marcada como `confirmado` fica sem evidência válida.
3. Todo documento gerado segue o template do seu tipo, tem frontmatter válido e caminhos relativos, e é gravado na base durante a análise.
4. Uma análise interrompida no meio é retomada numa sessão nova com todas as afirmações, evidências, perguntas e sugestões.
5. Os três fluxos funcionam de ponta a ponta pelos dois clientes (Claude Desktop e Claude Code CLI, no terminal embutido e no terminal do analista), com o mesmo documento final, e uma análise iniciada num cliente pode continuar no outro.
6. Descadastrar um projeto remove o registro do MCP e dos hooks da configuração do Claude, preservando o restante dela.
7. O app não lê nem grava credenciais do Claude (verificado por revisão de código e teste).
8. Reabrir um projeto após alterar arquivos marca como "a revalidar" as evidências e regras afetadas.
9. Exportação em Markdown e Word preserva seções, confiança e evidências.
