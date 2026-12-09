# `cba admin`: administrar o app pela linha de comando

Tudo o que se configura nas telas do app (conexões, projetos, base, acessos) tem, ou vai ter, um comando `cba admin <grupo> <ação>`. Este guia é para quem automatiza: um agente de IA no terminal do analista, um script, ou o próprio analista. O épico é o #492; a fundação, a #493. Cada grupo acrescenta a sua seção no fim deste guia.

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
| 5 | falha externa (rede, chaveiro, CLI do provider, disco, configuração ilegível) | `falha_externa` |

O código 2 nunca é usado: para o Claude Code, o código 2 de um hook bloqueia a ação. Na prática: com 1, corrija o comando; com 5, verifique o ambiente e tente de novo.

## Nunca pergunta nada

- **Ações destrutivas** (apagar, trocar algo que não volta) exigem `--confirmar`. Sem ela, o comando não faz nada, sai com código 1 (`confirmacao_necessaria`) e a mensagem diz exatamente o que faria. Um agente pode mostrar essa mensagem ao analista antes de repetir com `--confirmar`.
- **`--simular`**, onde a tela tem prévia (o inventário de um projeto, por exemplo), mostra a prévia sem gravar nada.
- As opções `--confirmar`, `--simular` e as de credencial só existem nas ações que as usam; o esquema diz quais (`destrutiva`, `simulavel`, `credencial`).

## Segredos

O valor de um token ou de uma senha **nunca** vai como argumento: ficaria no histórico do shell e na lista de processos. `--credencial`, `--token` e `--senha` são recusadas com a orientação. Use uma das duas:

```sh
# uma linha na entrada padrão (num terminal, sem eco)
printf '%s\n' "$TOKEN" | cba admin conexoes guardar-credencial gitlab-interno --credencial-stdin

# o nome de uma variável de ambiente
cba admin conexoes guardar-credencial gitlab-interno --credencial-env GITLAB_TOKEN
```

(Os comandos de conexões chegam com a #494; os exemplos mostram a forma.)

O valor lido entra no mascaramento central (#436) antes de qualquer outra coisa: a saída, o log e as mensagens de erro trocam o valor por `***`. As mensagens citam só a fonte (o nome da variável), nunca o valor.

## Com o app aberto

- Toda alteração da configuração (conexões, cadastro de projetos, configuração do app e preferências) é feita sob a trava `<dados>/config/.trava`, com gravação atômica. O CLI e a janela podem gravar ao mesmo tempo sem perder alteração.
- Cada alteração avisa as telas abertas pelo diário de eventos do app (`<dados>/eventos/_app.jsonl`): Configurações, Conexões e Projetos se atualizam em menos de 1 s.

## Nas sessões de análise, não

O `cba admin` é para quem administra o app, não para o agente que analisa um sistema. Nas sessões abertas nas pastas de um projeto cadastrado, o receptor de hooks nega qualquer `Bash` ou `PowerShell` que execute `cba admin` (pelo nome `cba`, `cba.exe` ou pelo caminho do executável), com a explicação para o agente. `cba mcp`, `cba hook` e os outros modos não são afetados. Administre o app num terminal fora das pastas dos projetos.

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

$ cba admin app situacao --json
{"ok": true, "dados": {"versao": "0.14.0", "base": "/Users/ana/Documents/ctower-business", "projetos": [{"id": "faturamento-exemplo", "nome": "Faturamento Exemplo"}], "conexoes": 2, "...": "..."}}

$ cba admin app nada; echo $?
erro: ação desconhecida em app: nada. Ações: situacao. Veja: cba admin app --help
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
| `situacao` | versão, diretório de dados, base de conhecimento, cliente de IA, primeiro uso, projetos cadastrados, quantidade de conexões e o comando `cba` no terminal |

## Para quem acrescenta um grupo

O registro fica em `ui/src-tauri/src/admin/`. Um grupo novo é um arquivo `admin/<grupo>.rs` com `pub const GRUPO: Grupo` e uma linha em `admin::GRUPOS`. Cada ação declara os argumentos, as opções, se é destrutiva, se tem prévia e se recebe credencial; a leitura dos argumentos, a ajuda e o esquema saem dessa declaração. A ação:

- chama a mesma função que o comando Tauri da tela chama (se a lógica estiver presa a `State` ou `AppHandle`, ela sai para uma função comum);
- devolve `Saida::nova(dados, texto)` ou um `ErroAdmin` com o código certo;
- nas destrutivas, chama `entrada.exigir_confirmacao("o que faria")` antes de mexer em algo;
- lê o segredo só por `entrada.credencial()`;
- grava configuração só por funções que passam por `travado::alterar` (a trava e o aviso às telas).

E acrescenta a sua seção em [Grupos](#grupos).
