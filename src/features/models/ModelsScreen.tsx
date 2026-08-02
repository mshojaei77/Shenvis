import { useEffect, useState } from "react";
import { getModels } from "../../lib/ipc";
import type { ModelInfo } from "../../lib/types";
import type { ShenvisStrings } from "../../i18n/strings";

interface ModelsScreenProps {
  strings: ShenvisStrings;
}

export default function ModelsScreen({ strings: t }: ModelsScreenProps) {
  const [models, setModels] = useState<ModelInfo[] | null>(null);

  useEffect(() => {
    void getModels().then(setModels);
  }, []);

  return (
    <div className="models-screen">
      <h1 className="screen-title">{t.modelsTitle}</h1>

      {models === null && <p className="empty-note">…</p>}

      {models !== null && models.length === 0 && <p className="empty-note">{t.notInstalled}</p>}

      {models !== null && models.length > 0 && (
        <div className="card table-card">
          <table className="table">
            <thead>
              <tr>
                <th>{t.tabModels}</th>
                <th>{t.license}</th>
                <th>{t.commercialUse}</th>
                <th>{t.sizeMb}</th>
                <th>{t.status}</th>
              </tr>
            </thead>
            <tbody>
              {models.map((model) => (
                <tr key={model.id}>
                  <td className="model-name" dir="auto">
                    {model.isDefault && (
                      <span className="badge badge-default">{t.defaultModel}</span>
                    )}{" "}
                    {model.sourceUrl ? (
                      <a href={model.sourceUrl} target="_blank" rel="noreferrer" dir="auto">
                        {model.name}
                      </a>
                    ) : (
                      model.name
                    )}
                  </td>
                  <td dir="auto">{model.license}</td>
                  <td>{model.commercialUse ? t.yes : t.no}</td>
                  <td dir="ltr">{model.sizeMb === null ? "—" : model.sizeMb}</td>
                  <td>
                    <span className={`badge ${model.status === "installed" ? "badge-ok" : "badge-dim"}`}>
                      {model.status === "installed" ? t.installed : t.notInstalled}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
