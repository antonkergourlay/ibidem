#!/usr/bin/env python3
"""Compare des modèles dans Ibidem : réponses, vitesse, mémoire. Mode d'emploi : LISEZMOI.md.

Ne lit que la boîte inventée par faux_mails.py, dans un dossier temporaire. Ne télécharge rien sans
--telecharger et sans confirmation.
"""
import argparse
import datetime
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

import faux_mails

ICI = os.path.dirname(os.path.abspath(__file__))
RACINE = os.path.dirname(os.path.dirname(ICI))
# Taille du téléchargement en Go (ollama.com, décembre 2026).
MODELES = {"qwen3.5:9b": 6.6, "gemma4:12b-it-qat": 7.2, "qwen3.5:4b": 3.4}
PORT = os.environ.get("IBIDEM_OLLAMA_PORT", "11434")
MOTEUR = "comparer_modeles"


def ollama(chemin, corps=None, attente=1800):
    donnees = None if corps is None else json.dumps(corps).encode()
    demande = urllib.request.Request(f"http://127.0.0.1:{PORT}{chemin}", data=donnees)
    # Sans proxy : Ollama est sur cet ordinateur.
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(demande, timeout=attente) as r:
        texte = r.read()
    return json.loads(texte) if texte.strip() else {}


def memoire_totale():
    return os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")


def memoire_echangee():
    """Go de mémoire que l'ordinateur a dû mettre sur le disque : si ce chiffre monte, le modèle est trop gros."""
    if sys.platform == "darwin":
        texte = subprocess.run(["sysctl", "-n", "vm.swapusage"], capture_output=True, text=True).stdout
        trouve = re.search(r"used = ([\d.,]+)M", texte)
        return float(trouve.group(1).replace(",", ".")) / 1024 if trouve else None
    try:
        champs = dict(ligne.split(":") for ligne in open("/proc/meminfo"))
        return (int(champs["SwapTotal"].split()[0]) - int(champs["SwapFree"].split()[0])) / 1024**2
    except (OSError, KeyError):
        return None


def verifier_modeles(voulus, telecharger):
    try:
        version = ollama("/api/version", attente=5)["version"]
        presents = {m["name"] for m in ollama("/api/tags", attente=10)["models"]}
    except (urllib.error.URLError, OSError):
        sys.exit("Ollama ne répond pas. Ouvrez l'application Ollama, puis relancez.")
    manquants = [m for m in voulus if m not in presents]
    if manquants:
        print("Modèles absents de cet ordinateur :")
        for m in manquants:
            print(f"  {m} : {str(MODELES.get(m, '?')).replace('.', ',')} Go à télécharger")
        if not telecharger:
            sys.exit("Rien n'a été téléchargé. Ajoutez --telecharger pour les prendre, ou --modeles pour choisir ceux qui sont là.")
        if input("Télécharger maintenant ? (oui/non) ").strip().lower() != "oui":
            sys.exit("Rien n'a été téléchargé.")
        for m in manquants:
            print(f"Téléchargement de {m}…", flush=True)
            fin = ollama("/api/pull", {"model": m, "stream": False}, attente=6 * 3600)
            if fin.get("status") != "success":
                sys.exit(f"Le téléchargement de {m} a échoué : {fin}")
    return version


def construire():
    if not shutil.which("cargo"):
        sys.exit("Rust est introuvable. Lancez d'abord : source scripts/dev-env.sh")
    os.makedirs(os.path.join(RACINE, "dist"), exist_ok=True)
    print("Préparation du moteur d'Ibidem (plusieurs minutes la première fois)…", flush=True)
    r = subprocess.run(["cargo", "build", "--example", MOTEUR, "--message-format=json-render-diagnostics"],
                       cwd=os.path.join(RACINE, "src-tauri"), stdout=subprocess.PIPE, text=True)
    if r.returncode:
        sys.exit("La préparation a échoué, voir les lignes au-dessus.")
    for ligne in r.stdout.splitlines():
        message = json.loads(ligne)
        if message.get("executable") and message["target"]["name"] == MOTEUR:
            return message["executable"]
    sys.exit("Moteur introuvable après la préparation.")


def simple(texte):
    texte = re.sub(r"[*_`]", "", texte.lower())
    texte = re.sub(r"[\u00a0\u202f\u2009]", " ", texte)
    texte = texte.replace("\u2019", "'").replace("\u2011", "-")
    # « 1er », « 09h30 » et les espaces doubles ne doivent pas faire échouer une bonne réponse.
    return re.sub(r"\s+", " ", texte)


def juste(question, reponse):
    if not reponse:
        return False
    texte = simple(reponse)
    return (all(re.search(r, texte) for r in question["doit"])
            and not any(re.search(r, texte) for r in question["interdit"]))


def decharger(modele):
    ollama("/api/generate", {"model": modele, "keep_alive": 0})
    for _ in range(60):
        if not occupation(modele):
            return
        time.sleep(0.5)


def mesurer(modele, contexte, passage):
    """Démarrage à froid, puis lecture d'un long texte et écriture d'une réponse."""
    decharger(modele)
    debut = time.monotonic()
    ollama("/api/generate", {"model": modele, "options": {"num_ctx": contexte}, "keep_alive": "10m"})
    demarrage = time.monotonic() - debut
    # Un texte différent à chaque passage : Ollama garderait sinon en mémoire celui qu'il a déjà lu.
    lettre = " ".join(f"Le {i + passage * 100} mars, le jardin de la maison était calme et la mairie fermée." for i in range(1, 90))
    r = ollama("/api/generate", {
        "model": modele, "prompt": f"Passage {passage}. {lettre}\nRaconte la suite en quinze phrases.",
        "stream": False, "think": False, "keep_alive": "10m",
        "options": {"num_ctx": contexte, "num_predict": 200, "temperature": 0.3}})
    return {
        "demarrage_s": demarrage,
        "lecture": r["prompt_eval_count"] / r["prompt_eval_duration"] * 1e9,
        "ecriture": r["eval_count"] / r["eval_duration"] * 1e9,
    }


def occupation(modele):
    for m in ollama("/api/ps").get("models", []):
        if m["name"] == modele:
            return {"memoire_go": m["size"] / 1e9, "part_graphique": m.get("size_vram", 0) / m["size"]}
    return {}


def fr(nombre, decimales=0):
    return "?" if nombre is None else f"{nombre:.{decimales}f}".replace(".", ",")


def rapport(questions, reponses, mesures, passages, entete):
    modeles = list(mesures)
    lignes = ["# Comparaison des modèles", "", *entete, "", "## Résultat", "",
              "| Modèle | Réponses justes | Temps par question (médiane) | Le plus long | Premier mot | Mémoire | Démarrage | Lecture | Écriture |",
              "|---|---|---|---|---|---|---|---|---|"]
    for m in modeles:
        siennes = [r for r in reponses if r["model"] == m]
        temps = [r["seconds"] for r in siennes]
        premiers = [r["first_word"] for r in siennes if r.get("first_word") is not None]
        v = mesures[m]
        moyenne = lambda cle: statistics.mean(x[cle] for x in v if cle in x) if any(cle in x for x in v) else None
        lignes.append(
            f"| {m} | {sum(r['juste'] for r in siennes)} sur {len(siennes)} | {fr(statistics.median(temps), 1)} s | {fr(max(temps), 1)} s "
            f"| {fr(statistics.median(premiers) if premiers else None, 1)} s | {fr(moyenne('memoire_go'), 1)} Go | {fr(moyenne('demarrage_s'), 1)} s "
            f"| {fr(moyenne('lecture'))} mots-clés/s | {fr(moyenne('ecriture'), 1)} mots-clés/s |".replace("mots-clés", "jetons"))
    lignes += ["", "Un jeton vaut environ trois quarts de mot. Premier mot : l'attente avant que la réponse s'affiche.", "",
               "Mémoire mise sur le disque par l'ordinateur, avant et après chaque modèle (si elle monte nettement, le modèle est trop gros) :", ""]
    for m in modeles:
        lignes.append(f"- {m} : " + ", ".join(f"{fr(x['echange_avant'], 1)} puis {fr(x['echange_apres'], 1)} Go" for x in mesures[m]))
    lignes += ["", "## Par question", "", "| Question | " + " | ".join(modeles) + " |", "|---" * (len(modeles) + 1) + "|"]
    for q in questions:
        cases = []
        for m in modeles:
            siennes = [r for r in reponses if r["model"] == m and r["id"] == q["id"]]
            cases.append(f"{sum(r['juste'] for r in siennes)}/{passages}")
        lignes.append(f"| {q['question']} | " + " | ".join(cases) + " |")
    lignes += ["", "## Les réponses, à relire", "",
               "Le tri automatique cherche seulement les bons mots et les bons chiffres. Relisez pour juger le français et la clarté."]
    for q in questions:
        lignes += ["", f"### {q['question']}", "", f"Attendu : {q['attendu']}"]
        for m in modeles:
            for r in (r for r in reponses if r["model"] == m and r["id"] == q["id"]):
                texte = r.get("answer") or f"(pas de réponse : {r.get('error')})"
                recherches = "; ".join(f"{outil} {detail}".strip() for outil, detail, _ in r["steps"]) or "aucune recherche"
                lignes += ["", f"**{m}**, passage {r['round']}, {fr(r['seconds'], 1)} s, {'juste' if r['juste'] else 'à vérifier'} ({recherches})", "",
                           *("> " + ligne for ligne in texte.splitlines())]
    return "\n".join(lignes) + "\n"


def main():
    a = argparse.ArgumentParser(description="Compare des modèles dans Ibidem, sur des mails inventés.")
    a.add_argument("--modeles", nargs="+", default=list(MODELES))
    a.add_argument("--passages", type=int, default=3, help="nombre de fois où chaque question est posée (3 par défaut)")
    a.add_argument("--telecharger", action="store_true", help="propose de télécharger les modèles absents")
    a.add_argument("--moteur", help="moteur déjà construit")
    o = a.parse_args()
    if o.passages < 1:
        a.error("--passages doit valoir au moins 1")
    with open(os.path.join(ICI, "questions.json"), encoding="utf-8") as f:
        questions = json.load(f)
    version = verifier_modeles(o.modeles, o.telecharger)
    moteur = os.path.abspath(o.moteur) if o.moteur else construire()
    # Comme Ibidem (limits() dans src-tauri/src/chat/mod.rs).
    contexte = 16384 if round(memoire_totale() / 1024**3) >= 16 else 8192
    dossier = os.path.join(ICI, "resultats", datetime.datetime.now().strftime("%Y-%m-%d_%H-%M-%S"))
    os.makedirs(dossier)
    reponses, mesures = [], {m: [] for m in o.modeles}
    par_id = {q["id"]: q for q in questions}
    entete = [f"{datetime.date.today():%d/%m/%Y}, {platform.system()} {platform.machine()}, {memoire_totale() / 1024**3:.0f} Go, Ollama {version}, "
              f"{len(questions)} questions, {o.passages} passage(s)."]

    def enregistrer():
        faits = {m: v for m, v in mesures.items() if v}
        if faits:
            with open(os.path.join(dossier, "rapport.md"), "w", encoding="utf-8") as f:
                f.write(rapport(questions, reponses, faits, o.passages, entete))

    with tempfile.TemporaryDirectory(prefix="ibidem-comparaison-") as tmp:
        boite = os.path.join(tmp, "Mails inventés.mbox")
        faux_mails.ecrire(boite)
        for passage in range(1, o.passages + 1):
            # L'ordre tourne : un portable qui chauffe ralentit, et ce ne doit pas être toujours le même modèle.
            decalage = (passage - 1) % len(o.modeles)
            for m in o.modeles[decalage:] + o.modeles[:decalage]:
                print(f"\nPassage {passage}/{o.passages} : {m}", flush=True)
                avant = memoire_echangee()
                vitesse = mesurer(m, contexte, passage)
                donnees = os.path.join(tmp, f"donnees-{passage}-{o.modeles.index(m)}")
                p = subprocess.Popen([moteur, boite, donnees, os.path.join(ICI, "questions.json"), m, str(passage)],
                                     stdout=subprocess.PIPE, text=True, encoding="utf-8")
                for ligne in p.stdout:
                    r = json.loads(ligne)
                    r["juste"] = juste(par_id[r["id"]], r.get("answer"))
                    reponses.append(r)
                    with open(os.path.join(dossier, "reponses.jsonl"), "a", encoding="utf-8") as f:
                        f.write(json.dumps(r, ensure_ascii=False) + "\n")
                    print(f"  {'juste     ' if r['juste'] else 'à vérifier'} {fr(r['seconds'], 1):>6} s  {par_id[r['id']]['question']}", flush=True)
                if p.wait():
                    sys.exit(f"Le moteur s'est arrêté pendant {m}. Les réponses déjà reçues sont dans {dossier}")
                mesures[m].append({**vitesse, **occupation(m), "echange_avant": avant, "echange_apres": memoire_echangee()})
                decharger(m)
                enregistrer()
    print(f"\nTerminé. Rapport : {os.path.join(dossier, 'rapport.md')}")


if __name__ == "__main__":
    main()
