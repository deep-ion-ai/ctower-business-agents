# `cba admin`: administrar o app pela linha de comando

Tudo o que se configura nas telas do app (cliente de IA, base, clones, textos, conexões, projetos e acessos) tem um comando `cba admin <grupo> <ação>`. Este guia é para quem automatiza: um agente de IA no terminal do analista, um script, ou o próprio analista. O épico é o #492; a fundação, a #493. Cada grupo tem a sua seção em [Grupos](#grupos).

O CLI chama as mesmas funções que as telas chamam: a regra de negócio é uma só. Ele funciona com o app aberto ou fechado.

## Começando

```sh
cba admin --help                 # grupos e opções comuns
cba admin app --help             # ações do grupo
cba admin app situacao --help    # argumentos e opções da ação
cba admin esquema --json         # tudo isso em JSON, para um agente
cba admin app situacao --json    # um comando de verdade
```

Para um agente, o caminho é `cba admin esquema --json`: ele descreve os grupos, as ações, os argumentos, as opções (com o tipo do valor e se são obrigatórias), o que cada ação devolve, os códigos de saída e os códigos de erro. O campo `formato` do esquema só muda quando um campo existente muda de sentido ou sai.

### Onde está o `cba`

| Sistema | Comando |
|---|---|
| Windows | o instalador põe a pasta do app no PATH do usuário (`cba.exe`) |
| macOS | `~/.local/bin/cba`, um link para o executável dentro do app. O `install.sh` cria o link; quem instalou pelo DMG usa **Configurações › Instalar o comando cba no terminal**. Se `~/.local/bin` não estiver no PATH, os dois acrescentam um bloco marcado (`# cba: comando do Ctower Business Agents`) ao `~/.zprofile` |
| Linux | `~/.local/bin/cba`, pela instalação do código-fonte |

Depois de instalar, abra um terminal novo e confira com `cba --version`.

No Windows, o executável é do subsistema gráfico: num terminal, o prompt pode voltar antes da saída aparecer. Scripts capturam a saída por pipe, o que funciona sempre (`cba admin app situacao --json | Out-String`).

## Contrato de saída

- **Texto (padrão):** um resumo legível em pt-BR no stdout. O erro vai para o stderr, começando com `erro: `.
- **`--json`:** um objeto só por execução, no stdout:

  ```json
  {"ok": true, "dados": { "...": "o retorno da ação" }}
  ```

  ```json
  {"ok": false, "erro": {"codigo": "nao_encontrado", "mensagem": "a conexão \"x\" não está cadastrada"}}
  ```

- **`erro.detalhes`** (opcional): dados estruturados do erro, para agir sem ler a mensagem. Hoje: os passos de um `conexao testar` que falhou, os projetos que usam uma conexão (`usos`), as integrações de um `projeto repositorios prontidao` que falhou e a conferência da pasta recusada em `base configurar` e `base trocar`.
- **Avisos** vão sempre para o stderr (`aviso: …`), nos dois modos. O stdout do `--json` tem só o objeto.
- Os campos de `dados` usam os mesmos nomes das telas (camelCase: `diretorioDados`, `primeiroUsoConcluido`). A ordem das chaves não é garantida.
- `--json` e `--help` valem em qualquer posição.

### Códigos de saída

| Código | Quando | `erro.codigo` |
|---|---|---|
| 0 | sucesso | |
| 1 | erro de uso ou validação; ação destrutiva sem `--confirmar` | `uso`, `validacao`, `confirmacao_necessaria` |
| 3 | não encontrado | `nao_encontrado` |
| 4 | conflito (em uso, alterado por outro processo, já existe) | `conflito` |
| 5 | falha externa (rede, chaveiro, CLI do provider, disco, configuração ilegível, teste de conexão com passo falho) | `falha_externa` |

O código 2 nunca é usado: para o Claude Code, o código 2 de um hook bloqueia a ação. Na prática: com 1, corrija o comando; com 5, verifique o ambiente e tente de novo.

## Nunca pergunta nada

- **Ações destrutivas** (apagar, trocar algo que não volta) exigem `--confirmar`. Sem ela, o comando não faz nada, sai com código 1 (`confirmacao_necessaria`) e a mensagem diz exatamente o que faria. Um agente pode mostrar essa mensagem ao analista antes de repetir com `--confirmar`.
- **`--simular`**, onde a tela tem prévia (o inventário de um projeto, por exemplo), mostra a prévia sem gravar nada.
- As opções `--confirmar`, `--simular` e as de credencial só existem nas ações que as usam; o esquema diz quais (`destrutiva`, `simulavel`, `credencial`).

## Segredos

O valor de um token ou de uma senha **nunca** vai como argumento: ficaria no histórico do shell e na lista de processos. `--credencial`, `--token` e `--senha` são recusadas com a orientação. Use uma das duas:

```sh
# uma linha na entrada padrão (num terminal, sem eco)
printf '%s\n' "$TOKEN" | cba admin conexao credencial gitlab-interno --credencial-stdin

# o nome de uma variável de ambiente
cba admin conexao credencial gitlab-interno --credencial-env GITLAB_TOKEN
```

O valor lido entra no mascaramento central (#436) antes de qualquer outra coisa: a saída, o log e as mensagens de erro trocam o valor por `***`. As mensagens citam só a fonte (o nome da variável), nunca o valor.

## Com o app aberto

- Toda alteração da configuração (conexões, cadastro de projetos, configuração do app e preferências) é feita sob a trava `<dados>/config/.trava`, com gravação atômica. O CLI e a janela podem gravar ao mesmo tempo sem perder alteração.
- Cada alteração avisa as telas abertas pelo diário de eventos do app (`<dados>/eventos/_app.jsonl`): Configurações, Conexões e Projetos se atualizam em menos de 1 s.

## Nas sessões de análise, não

O `cba admin` é para quem administra o app, não para o agente que analisa um sistema. Nas sessões abertas nas pastas de um projeto cadastrado, o receptor de hooks nega qualquer `Bash` ou `PowerShell` que execute `cba admin` (pelo nome `cba`, `cba.exe` ou pelo caminho do executável), com a explicação para o agente. `cba mcp`, `cba hook` e os outros modos não são afetados. Administre o app num terminal fora das pastas dos projetos.

## O assistente de configuração do app

O app oferece o `cba admin` a um agente pelo botão "Configurar com o assistente" (no primeiro uso, no Início e nas Configurações) e por "Resolver com o assistente" num passo da Saúde do cadastro que falhou. O botão abre o terminal embutido com o Claude Code na aba "Assistente de configuração", numa pasta própria do diretório de dados (`<dados>/assistente-configuracao/`), fora das pastas dos projetos: por isso a proteção acima não vale para ela.

A cada abertura, o app recria nessa pasta:

- `CLAUDE.md`: as regras fixas do assistente. Usar só o `cba admin`, pelo caminho do executável do app (funciona sem o `cba` no PATH), descobrindo os comandos por `cba admin esquema --json`; conferir com `app situacao` e `projeto saude` antes e depois de alterar; explicar cada alteração antes de fazer; nunca editar arquivos de configuração à mão; nunca pedir nem aceitar token ou senha na conversa (o agente diz onde informar a credencial, na tela de Conexões ou de Acessos, ou entrega o comando com `--credencial-stdin` para o analista rodar no próprio terminal).
- `.claude/settings.local.json`: `allow` para as ações de leitura de cada grupo (`listar`, `mostrar`, `situacao`, `saude`, `testar`, `tipos`, `hosts`) e para `esquema`, que rodam sem pedir permissão. As demais ações pedem a aprovação do analista no Claude Code. A edição do diretório de dados é negada.

A primeira mensagem é o prompt editável `_templates/prompts/assistente-configuracao.md` (Configurações › Modelos e prompts), com as variáveis `{{contexto}}` (o motivo da abertura), `{{situacao}}` (o texto de `cba admin app situacao`) e `{{projeto}}`. Sem base escolhida, vale o texto padrão do app. Com o Claude Desktop como cliente, ou sem o Claude Code instalado, os botões ficam desabilitados com a explicação.

Na primeira abertura, o Claude Code pergunta uma vez se você confia na pasta do assistente.

## Exemplo de ponta a ponta

```sh
$ cba admin app situacao
Ctower Business Agents 0.14.0
Diretório de dados: /Users/ana/Library/Application Support/ai.deep-ion.ctower-business-agents
Base de conhecimento: /Users/ana/Documents/ctower-business
Cliente de IA: Claude Code no terminal do app
Primeiro uso: concluído
Projetos (1):
  Faturamento Exemplo (faturamento-exemplo)
Conexões: 2
Comando cba no terminal: instalado (/Users/ana/.local/bin/cba)
Pronto: sim

$ cba admin app situacao --json
{"ok": true, "dados": {"versao": "0.14.0", "base": "/Users/ana/Documents/ctower-business", "projetos": [{"id": "faturamento-exemplo", "nome": "Faturamento Exemplo"}], "conexoes": 2, "pronto": true, "pendencias": [], "...": "..."}}

$ cba admin app nada; echo $?
erro: ação desconhecida em app: nada. Ações: situacao, cliente, primeiro-uso. Veja: cba admin app --help
1
```

Num script:

```sh
if ! saida=$(cba admin app situacao --json); then
  echo "falhou (código $?)" >&2
fi
base=$(printf '%s' "$saida" | jq -r '.dados.base')
```

## Grupos

### `app`

| Ação | O que faz |
|---|---|
| `situacao` | versão, diretório de dados, base de conhecimento, cliente de IA, primeiro uso, projetos cadastrados, quantidade de conexões, o comando `cba` no terminal e as pendências |
| `cliente claude-code\|claude-desktop` | como conversar com a IA, o primeiro passo do assistente: Claude Code no terminal do app (o recomendado) ou Claude Desktop |
| `primeiro-uso concluir` | marca o primeiro uso como concluído: o app passa a abrir direto no Início. Exige a base; os projetos podem vir depois |

`situacao --json` é a verificação de "está tudo pronto?" para um agente: `pronto` é `true` quando não há `pendencias`, e cada pendência traz `id` (`cliente`, `base`, `primeiro_uso`, `projeto`), `mensagem` e `orientacao`, o comando que resolve. Sai com 0 mesmo com pendências.

Do zero, sem abrir telas:

```sh
cba admin app cliente claude-code
cba admin base configurar /Users/ana/Documents/ctower-business
cba admin app primeiro-uso concluir          # o app abre no Início, pronto para cadastrar projetos
cba admin projeto cadastrar --nome "Faturamento" --pasta /Users/ana/src/faturamento
cba admin app situacao --json | jq '.dados | {pronto, pendencias}'
```

### `base`

A pasta da base de conhecimento, como o primeiro uso e Configurações › Base. Usam as mesmas funções das telas: as recusas da pasta, a troca com cópia conferida e a reconstrução do índice.

| Ação | O que faz |
|---|---|
| `mostrar` | caminho, arquivos, tamanho, se é repositório git e quando o índice foi atualizado (`indiceAtualizadoEm`, segundos desde 1970) |
| `configurar <pasta> [--simular]` | escolhe a pasta no primeiro uso: confere, cria (ou completa) e grava. `--simular` mostra a conferência (`estado` e `recusa`) sem criar nada. Na pasta já escolhida, só recria o que faltar |
| `trocar <pasta> --modo mover\|reapontar [--simular] --confirmar` | troca a pasta, como a tela. `mover` copia a base para uma pasta nova ou vazia, confere cada arquivo, passa a usar a nova e apaga a antiga; `reapontar` passa a usar a outra pasta, e os documentos da atual ficam lá. `--simular` mostra a conferência dos dois modos |
| `reindexar` | reconstrói o índice de busca a partir da base inteira |

As recusas são as da tela, com código 1 e a conferência em `erro.detalhes`: pasta temporária, no diretório de dados do app, dentro das pastas (ou do repositório) de um projeto, a mesma base, dentro da base atual ou que contém a base atual; e, para `mover`, destino com outros arquivos, base atual inexistente ou com link simbólico (use `reapontar` ou mova à mão). Conversas do Claude ainda abertas não impedem a troca, como na tela: saem como aviso (e na mensagem do `--confirmar`), para fechá-las antes.

Com o app aberto: durante a troca, a vigia que mantém o índice em dia para (a trava `<dados>/indice/.troca-da-base`), e o app a religa na base nova quando recebe o aviso da configuração. Isso vale para a troca pela tela e pelo CLI.

```sh
cba admin base trocar /Volumes/Dados/ctower-business --modo mover --simular
cba admin base trocar /Volumes/Dados/ctower-business --modo mover          # erro 1: diz o que faria
cba admin base trocar /Volumes/Dados/ctower-business --modo mover --confirmar
```

Códigos desta família:

| Código | Quando |
|---|---|
| 1 | pasta recusada; `--modo` desconhecido; `trocar` sem `--confirmar` |
| 3 | `mostrar` ou `reindexar` sem base escolhida (ou com a pasta apagada) |
| 4 | `configurar` com outra base já escolhida: use `trocar` |
| 5 | configuração ilegível, disco, cópia que não confere, índice |

### `clones`

| Ação | O que faz |
|---|---|
| `pasta` | a pasta base dos clones dos repositórios de código: a escolhida ou a sugerida (`Documentos/ctower-business-repos`), com `escolhida` e `sugerida` |
| `pasta <pasta>` | grava a escolhida (caminho completo; relativo é recusado com 1) |

### `textos`

Os textos editáveis da base: templates, roteiros, prompts prontos, a exportação em HTML e as regras de cada projeto, como Configurações › Textos. Um texto é identificado pelo `arquivo`, o caminho relativo à base que `listar` mostra. Exigem a base escolhida (sem ela, código 1).

| Ação | O que faz |
|---|---|
| `listar` | os textos, com `grupo`, `id`, `rotulo`, `arquivo` e `estado` (`padrao`: vale o do app; `igualAoPadrao`; `editado`: a cópia da base vale; `ilegivel`) |
| `exportar <arquivo>` | o texto que vale hoje. Em texto, só o conteúdo (`> arquivo.md`); em JSON, também o padrão, as variáveis aceitas e a `versao` |
| `restaurar <arquivo> --confirmar` | volta ao padrão: apaga a cópia da base (nas regras de um projeto, grava o padrão por cima). No padrão, não faz nada e sai com 0 |

Um `arquivo` que não é texto editável sai com 3.

### `conexao`

As conexões externas (GitHub, GitLab, Jira, bancos) que as telas de Configurações › Conexões cadastram e que os projetos referenciam pelo `id`. Usam as mesmas funções das telas: validação do descritor do tipo, trava, aviso às telas abertas e a regra de "em uso".

| Ação | O que faz |
|---|---|
| `tipos` | os tipos, com as capacidades, o formato do endereço, as fontes de credencial aceitas, os campos de `--opcao` e os passos do teste |
| `listar` | tipo, endereço, fonte da credencial (e se há valor guardado), último teste e projetos que usam |
| `mostrar <id>` | uma conexão |
| `criar --tipo T --nome N [--endereco URL] [--opcao chave=valor …] [--credencial FONTE]` | cadastra; o `id` sai do nome (`GitLab interno` → `gitlab-interno`) |
| `editar <id> [as mesmas opções]` | muda só o que for passado; `--opcao chave=` remove a opção |
| `credencial <id>` | guarda no chaveiro o valor lido de `--credencial-stdin` ou `--credencial-env NOME` |
| `testar <id>` | roda os passos de prontidão do tipo |
| `remover <id> --confirmar` | apaga a conexão e o token que o app guardou para ela |

`--credencial` diz **de onde** vem a credencial, nunca o valor: `chaveiro` (o app guarda, a fonte padrão dos tipos que a aceitam), `comando:<cmd>`, `cli` (o login da CLI do provider), `arquivo:<caminho>` ou `nenhuma`. `cba admin conexao tipos` mostra quais o tipo aceita. Para guardar o valor, junte `--credencial-stdin` ou `--credencial-env NOME` a `criar` ou `editar`, ou use `credencial`. Nenhum comando devolve o valor de uma credencial: `listar` e `mostrar` dizem só a fonte e, no chaveiro, se há valor guardado (`credencialGuardada`).

```sh
cba admin conexao tipos --json
printf '%s\n' "$GITLAB_TOKEN" | cba admin conexao criar --tipo gitlab --nome "GitLab interno" \
    --endereco https://gitlab.example.com --credencial-stdin
cba admin conexao criar --tipo jira --nome "Jira da empresa" --endereco https://jira.example.com \
    --opcao config_file=/home/ana/.jira.yml --credencial comando:"pass show jira"
cba admin conexao testar gitlab-interno --json
```

Códigos desta família:

| Código | Quando |
|---|---|
| 1 | tipo, opção, fonte de credencial ou endereço que o descritor recusa; `remover` sem `--confirmar` |
| 3 | a conexão não está cadastrada |
| 4 | o nome já existe; `remover` ou mudança de tipo/endereço de uma conexão que algum projeto usa (`erro.detalhes.usos` lista quais) |
| 5 | chaveiro ou disco com falha; `testar` com algum passo falho |

`testar` devolve em `dados.passos` cada passo (`id`, `rotulo`, `situacao` = `ok`, `falhou` ou `pulado`, `detalhe`, `orientacao` quando falha). Se algum falhar, sai com 5 e os mesmos dados vão em `erro.detalhes`; no modo texto, o erro traz cada passo e o "Como resolver".

### `projeto`

Os projetos que o primeiro uso e Configurações › Projetos cadastram. Usam as mesmas funções das telas: a prévia e o cadastro com inventário, o ajuste do que é analisado, os repositórios (com a regra de que um repositório cadastrado não sai e o tipo do rastreador não muda), os entregáveis, o preparo do ambiente do Claude e o descadastro.

| Ação | O que faz |
|---|---|
| `listar` | os projetos, com pastas, repositórios e demandas |
| `mostrar <id>` | pastas, repositórios, rastreador, destino da documentação, entregáveis e o estado do ambiente do Claude e da proteção |
| `cadastrar --nome N --pasta P [--pasta …] [--exclusao X …] [--inclusao X …] [--simular]` | inventaria as pastas e cria o projeto na base (a base precisa estar escolhida); o `id` sai do nome. `--simular` = a prévia da tela de cadastro, sem gravar |
| `editar <id> [--pasta …] [--exclusao …] [--inclusao …] [--mascarar-demanda sim\|nao] [--atualizar-codigo sim\|nao] [--simular]` | cada lista passada substitui a atual (`--exclusao=` vazia limpa); refaz o inventário. `--simular` = a prévia, sem gravar |
| `repositorios <id> detectar [--pasta P]` | os repositórios git nas pastas do projeto (ou em `P`), com o remoto |
| `repositorios <id> definir --conexao C --pasta P [--url U \| --caminho C] [--branch B]` | acrescenta um repositório de código ou atualiza o de mesmo host e caminho (só o que for passado). Sem `--url` e `--caminho`, saem do remoto git da pasta |
| `repositorios <id> prontidao` | confere código, demandas e documentação passo a passo; sai com 5 se algum passo falhar (os passos em `erro.detalhes`) |
| `rastreador <id> --conexao C [--chave K] [--jql J \| --sprint-ativa] [--max-issues N]` | de onde vêm as demandas. `K` = `dono/repo` (GitHub), `grupo/projeto` (GitLab) ou a chave do projeto no Jira (`FAT`). No Jira, sem `--jql`, só a sprint ativa |
| `docs <id> --conexao C [--url U \| --caminho C] [--pasta P] [--branch B] [--subpasta S]` | a documentação num repositório só dela (`--pasta` é o clone, `--branch` a base do PR/MR) |
| `docs <id> --codigo HOST/CAMINHO --subpasta S` | a documentação numa subpasta de um repositório de código do projeto |
| `docs <id> --remover` | tira o destino (e a cópia da documentação externa na base) |
| `entregaveis <id> [--metodologia agil\|rup\|personalizado] [--ligar T …] [--desligar T …] [--padrao T] [--template T=arquivo.md …] [--destino T=D …]` | sem opções, mostra o catálogo e o que vale. A metodologia aplica a predefinição; mudar um tipo à mão passa para `personalizado`. `D` = `exportar`, `repositorio_docs` ou `comentario_rastreador`; `T=` vazio no `--template` volta ao padrão |
| `ambiente <id> verificar` | o que falta no ambiente do Claude e a situação da proteção |
| `ambiente <id> preparar [--proteger] [--simular]` | grava o servidor MCP e os hooks e, com `--proteger`, liga a proteção contra edição, como a tela de preparo. `--simular` = o plano da tela de consentimento |
| `ambiente <id> desfazer --confirmar` | desliga a proteção e tira o servidor MCP e, no último projeto, os hooks |
| `saude <id>` | o checklist da tela "Saúde do cadastro", cada item com a orientação em comando |
| `mapear <id>` | gera de novo o mapa estrutural |
| `descadastrar <id> --confirmar` | desfaz o ambiente (proteção, servidor MCP e hooks) e só então apaga o cadastro, o inventário e o mapa. Os documentos na base ficam |

Cada repositório aponta para uma conexão (`cba admin conexao listar`): dela vêm o tipo, o host e a credencial. Um projeto pronto, só pelo terminal:

```sh
cba admin projeto cadastrar --nome "Faturamento" --pasta /home/ana/src/faturamento --simular
cba admin projeto cadastrar --nome "Faturamento" --pasta /home/ana/src/faturamento
cba admin projeto repositorios faturamento detectar
cba admin projeto repositorios faturamento definir --conexao github --pasta /home/ana/src/faturamento
cba admin projeto rastreador faturamento --conexao jira-da-empresa --chave FAT
cba admin projeto ambiente faturamento preparar --proteger
cba admin projeto saude faturamento --json | jq '.dados | {verde, pendencias}'
```

`saude --json` traz `verde` (todos os itens ok), `pendencias` (itens com problema, o número que a tela mostra), `erros` (o que não pôde ser conferido) e `itens`: cada um com `id` (`codigo`, `demandas`, `docs`, `leitura`, `agente`), `estado` (`ok`, `problema` ou `neutro`), `titulo`, `texto`, `acao` e `aba` (o botão e a aba da tela), `acessos` (o conserto é o token global do host) e `orientacao` (o comando que conserta; `null` no item ok). Sai com 0 mesmo com pendências. Como a tela, confere as integrações na rede. A regra do checklist é a mesma da tela: as duas são conferidas contra os mesmos casos (`ui/src/saudeProjeto.casos.json`).

Códigos desta família:

| Código | Quando |
|---|---|
| 1 | pasta, repositório, chave, JQL, tipo de entregável ou template que o cadastro recusa; operação desconhecida; `ambiente desfazer` ou `descadastrar` sem `--confirmar` |
| 3 | o projeto ou a conexão não está cadastrado |
| 4 | já existe um projeto com o mesmo `id` |
| 5 | disco, cadastro ilegível ou configuração do Claude Code inacessível; `repositorios prontidao` com algum passo falho |

### `acesso`

Os hosts do GitHub e do GitLab e os tokens (PAT) de cada um, como a seção **Acessos** das Configurações. O token vai para o chaveiro do sistema, e é de lá que o clone, o sync de issues e a publicação o leem: um token guardado aqui vale sem passar pela tela. Nenhum comando aceita o token como argumento, e nenhum o mostra: a saída traz só se há token (`guardado`) e de onde ele vem (`origem`: `chaveiro`, `comando` ou `nenhuma`), nunca o valor nem o texto do comando.

| Comando | O que faz |
|---|---|
| `acesso hosts` | os hosts conhecidos (`github.com`, os dos projetos e os acrescentados à mão), quem usa cada um, o estado do token e o último teste; e os repositórios com token próprio ou comando |
| `acesso host adicionar <host> [--forja github\|gitlab]` | acrescenta o host à lista (sem token ainda). A forja é `github` para `github.com` e `gitlab` para os outros |
| `acesso host remover <host> --confirmar` | apaga o token e o comando do host e o tira dos acrescentados à mão. Os repositórios com token próprio não mudam |
| `acesso token <host> --credencial-stdin` ou `--credencial-env NOME` | guarda o token global do host no chaveiro (e esquece o comando e o último teste) |
| `acesso token <host> --comando "<cmd>"` | usa um comando que imprime o token, no lugar do token guardado (que é apagado) |
| `acesso token <host> apagar --confirmar` | apaga o token e o comando do host; o host fica na lista |
| `acesso token-repositorio <host>/<caminho> --credencial-stdin` ou `--credencial-env NOME` | guarda o token só desse repositório. Vale quando o cadastro do repositório usa "token só deste repositório" |
| `acesso token-repositorio <host>/<caminho> apagar --confirmar` | apaga o token do repositório (ele volta ao token do host) |
| `acesso testar <host>` | testa o token do host na API da forja (precisa de `gh` ou `glab`; sem eles, testa pelo git num repositório que usa o host) e guarda o resultado |
| `acesso testar --repositorio <host>/<caminho>` | testa o acesso de leitura ao repositório com o token que ele usa (próprio, comando ou do host) |

Em `token` e `token-repositorio`, uma forma por vez: o token (`--credencial-*`), `--comando` ou `apagar`. O host é só o nome (`github.com`, sem `https://` nem caminho); o repositório é `host/caminho` (`github.com/dono/repo`).

```sh
cba admin acesso host adicionar gitlab.empresa.com
cba admin acesso token gitlab.empresa.com --credencial-env GITLAB_TOKEN
cba admin acesso testar gitlab.empresa.com
cba admin acesso token github.com --comando "pass show github | head -1"
cba admin acesso token-repositorio github.com/dono/web --credencial-env GH_WEB_TOKEN
cba admin acesso token gitlab.empresa.com apagar            # erro 1: diz o que faria
cba admin acesso token gitlab.empresa.com apagar --confirmar
```

`testar` separa as falhas pela mensagem, todas com código 5 (`falha_externa`):

| Mensagem começa com | Quando |
|---|---|
| `token recusado pela API do GitHub:` (ou `GitLab`) | a forja respondeu e recusou o token (inválido, expirado, revogado, sem permissão) |
| `host inacessível:` | não houve resposta: DNS, conexão, tempo, certificado |
| `o teste de … falhou:` | outra falha, como a CLI da forja (`gh`, `glab`) não instalada |

Sem token guardado, ou com o repositório usando um token próprio que não está no chaveiro, o código é 3 (`nao_encontrado`). Um token guardado para um host que ainda não está na lista das telas vale (o clone o usa), mas sai um aviso no stderr com o `host adicionar` que faz o host aparecer lá.

Com o app aberto: um token guardado ou apagado pelo CLI avisa as telas (Acessos se atualiza sozinha) e o app esvazia o cache de credenciais do processo, então o novo valor vale na hora.

## Para quem acrescenta um grupo

O registro fica em `ui/src-tauri/src/admin/`. Um grupo novo é um arquivo `admin/<grupo>.rs` com `pub const GRUPO: Grupo` e uma linha em `admin::GRUPOS`. Cada ação declara os argumentos, as opções, se é destrutiva, se tem prévia e se recebe credencial; a leitura dos argumentos, a ajuda e o esquema saem dessa declaração. A ação:

- chama a mesma função que o comando Tauri da tela chama (se a lógica estiver presa a `State` ou `AppHandle`, ela sai para uma função comum);
- devolve `Saida::nova(dados, texto)` ou um `ErroAdmin` com o código certo;
- nas destrutivas, chama `entrada.exigir_confirmacao("o que faria")` antes de mexer em algo;
- lê o segredo só por `entrada.credencial()`;
- grava configuração só por funções que passam por `travado::alterar` (a trava e o aviso às telas).

E acrescenta a sua seção em [Grupos](#grupos).
