"""Catálogo de Foundry Local como fuente de modelos (P076; spec §143).

Separa el catálogo de la fuente: los candidatos del catálogo de Foundry se
mapean a candidatos de fuente de LARM con ownership HOST_MANAGED — el cache
y las descargas los gestiona Foundry, nunca LARM. Sólo son candidatos
utilizables los modelos `cached` (descargados) o `Public` (fuente pública
descargable por Foundry); lo que Foundry no expone no se inventa.
"""

from __future__ import annotations


def catalog_to_candidates(models: list[dict]) -> list[dict]:
    """Mapea el catálogo JSON de Foundry a candidatos de fuente de LARM."""
    candidates = []
    for model in models:
        source = str(model.get("source", ""))
        candidates.append(
            {
                "candidate_id": str(model.get("id", "")),
                "alias": model.get("alias"),
                "public_catalog": source == "Public",
                "already_cached": bool(model.get("cached")),
                "file_size_mb": model.get("fileSizeMb"),
                "license": model.get("license"),
                "execution_provider": model.get("executionProvider"),
                "ownership": "HOST_MANAGED",
            }
        )
    return candidates


def usable_candidates(candidates: list[dict]) -> list[dict]:
    """Candidatos utilizables: ya descargados (cached) o del catálogo
    público; lo demás (local sin exposición, desconocido) no se propone."""
    return [c for c in candidates if c["already_cached"] or c["public_catalog"]]
