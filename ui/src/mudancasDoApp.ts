import { useEffect, useRef } from "react";
import { apiAnaliseTauri, type AvisoAnalise } from "./analise";

/**
 * Nome reservado do diário do app (#493; `DIARIO_DO_APP` no cba-core): a vigia das
 * análises com este "projeto" avisa das mudanças na configuração do app, feitas pela
 * janela ou pelo `cba admin` no terminal.
 */
export const DIARIO_DO_APP = "_app";

/**
 * O que mudou, no campo `mudanca` dos avisos do diário do app (o `analise` vem vazio e
 * a `versao` é 0). Um aviso `reinicio` pede para reler tudo.
 */
export type MudancaDoApp = "conexoes" | "projetos" | "configuracao";

/** A vigia dos avisos: a mesma das análises (`ApiAnalise.vigiar`). */
export type VigiarAvisos = (
  projeto: string,
  aoAviso: (a: AvisoAnalise) => void,
) => Promise<() => void>;

export const vigiarAvisosTauri: VigiarAvisos = (projeto, aoAviso) =>
  apiAnaliseTauri.vigiar(projeto, aoAviso);

/**
 * Chama `aoMudar` quando o diário do app avisa de uma das `mudancas` (ou de um
 * reinício), para a tela aberta reler o que mostra em até ~1 s depois de um
 * `cba admin` no terminal. Assina uma vez por componente montado e cancela ao
 * desmontar; fora do Tauri (navegador, testes sem a API) não faz nada.
 *
 * As gravações do próprio app também geram aviso: `aoMudar` deve só reler, nunca
 * gravar, para não entrar em laço.
 */
export function useMudancasDoApp(
  mudancas: readonly MudancaDoApp[],
  aoMudar: () => void,
  vigiar: VigiarAvisos = vigiarAvisosTauri,
) {
  const reagir = useRef(aoMudar);
  reagir.current = aoMudar;
  // A lista costuma vir literal (nova a cada render): a chave diz quando mudou de fato.
  const chave = [...mudancas].sort().join(" ");

  useEffect(() => {
    const aceitas = new Set(chave.split(" "));
    let ativo = true;
    let parar: (() => void) | null = null;
    Promise.resolve()
      .then(() =>
        vigiar(DIARIO_DO_APP, (a) => {
          if (!ativo) return;
          if (a.tipo === "reinicio" || aceitas.has(a.mudanca)) reagir.current();
        }),
      )
      .then((p) => {
        if (typeof p !== "function") return;
        if (ativo) parar = p;
        else pararSemFalha(p);
      })
      // Sem o Tauri (ou sem a vigia), a tela fica sem a atualização ao vivo.
      .catch(() => undefined);
    return () => {
      ativo = false;
      if (parar) pararSemFalha(parar);
    };
  }, [vigiar, chave]);
}

/** Parar a vigia nunca derruba a tela que sai (ex.: sem o Tauri, nos testes). */
function pararSemFalha(parar: () => void) {
  try {
    parar();
  } catch {
    // A vigia já não existe: nada a parar.
  }
}
