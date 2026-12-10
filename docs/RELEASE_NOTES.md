## Installazione

### macOS (Apple Silicon M1–M4 e Intel)
1. Scarica `Specktor_x.y.z_universal.dmg`, aprilo e trascina **Specktor** in **Applicazioni**.
2. Al primo avvio macOS mostra un avviso, perché l'app non è firmata con un account Apple Developer. È normale.
3. Apri **Impostazioni di Sistema → Privacy e sicurezza**, scorri in basso e premi **Apri comunque** accanto a "Specktor". Conferma con la password.

Se macOS dice che l'app "è danneggiata", apri il Terminale e incolla:

```
xattr -dr com.apple.quarantine /Applications/Specktor.app
```

### Windows 10/11
1. Scarica `Specktor_x.y.z_x64-setup.exe` (oppure il `.msi`) e avvialo.
2. Se compare "Windows ha protetto il PC", premi **Ulteriori informazioni → Esegui comunque**.

---

## Install (English)
**macOS:** open the `.dmg`, drag Specktor to Applications. On first launch go to *System Settings → Privacy & Security → Open Anyway*. If macOS says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/Specktor.app` in Terminal.
**Windows:** run the `setup.exe`; on the SmartScreen warning choose *More info → Run anyway*.
