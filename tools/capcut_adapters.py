#!/usr/bin/env python3
"""Versioned adapter registry for local CapCut draft automation.

This module deliberately contains no file-writing code. It only answers two
questions before an automation is allowed to continue:

* does the project match a known CapCut/platform/schema/version combination?
* does that adapter advertise the requested operation?

Adding support for a new CapCut version therefore means adding a new
``AdapterSpec`` and tests. The existing adapter remains untouched until the
new format has been validated with a real fixture.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Iterable


VersionTuple = tuple[int, int, int, int]


@dataclass(frozen=True)
class AdapterSpec:
    """Compatibility contract for one CapCut draft family."""

    adapter_id: str
    app_source: str
    operating_system: str
    schema_versions: frozenset[int]
    min_app_version: tuple[int, int]
    max_app_version: tuple[int, int]
    operations: frozenset[str]
    description: str

    def matches(
        self,
        *,
        app_source: Any,
        operating_system: Any,
        schema_version: Any,
        app_version: VersionTuple | None,
    ) -> bool:
        if app_source != self.app_source:
            return False
        if str(operating_system or "").lower() != self.operating_system.lower():
            return False
        if schema_version not in self.schema_versions:
            return False
        if app_version is None:
            return False
        version_prefix = (app_version[0], app_version[1])
        return self.min_app_version <= version_prefix <= self.max_app_version

    def supports(self, operation: str | None) -> bool:
        return operation is None or operation in self.operations

    def to_dict(self) -> dict[str, Any]:
        return {
            "adapter_id": self.adapter_id,
            "app_source": self.app_source,
            "operating_system": self.operating_system,
            "schema_versions": sorted(self.schema_versions),
            "min_app_version": ".".join(str(value) for value in self.min_app_version),
            "max_app_version": ".".join(str(value) for value in self.max_app_version),
            "operations": sorted(self.operations),
            "description": self.description,
        }


@dataclass(frozen=True)
class AdapterDecision:
    """Explainable result of a registry lookup."""

    supported: bool
    adapter_id: str | None
    reason: str
    operation_supported: bool
    matching_adapters: tuple[str, ...] = ()
    spec: AdapterSpec | None = None

    def to_dict(self) -> dict[str, Any]:
        return {
            "supported": self.supported,
            "adapter_id": self.adapter_id,
            "reason": self.reason,
            "operation_supported": self.operation_supported,
            "matching_adapters": list(self.matching_adapters),
            "spec": self.spec.to_dict() if self.spec else None,
        }


class AdapterRegistry:
    """Ordered registry that refuses ambiguous compatibility matches."""

    def __init__(self, specs: Iterable[AdapterSpec] = ()) -> None:
        self._specs: list[AdapterSpec] = []
        for spec in specs:
            self.register(spec)

    def register(self, spec: AdapterSpec) -> None:
        if any(existing.adapter_id == spec.adapter_id for existing in self._specs):
            raise ValueError(f"Identifiant d'adaptateur déjà enregistré: {spec.adapter_id}")
        self._specs.append(spec)

    def specs(self) -> tuple[AdapterSpec, ...]:
        return tuple(self._specs)

    def resolve(
        self,
        data: dict[str, Any],
        app_version: VersionTuple | None,
        *,
        operation: str | None = None,
    ) -> AdapterDecision:
        platform = data.get("platform") if isinstance(data.get("platform"), dict) else {}
        app_source = platform.get("app_source")
        operating_system = platform.get("os")
        schema_version = data.get("version")
        matches = tuple(
            spec
            for spec in self._specs
            if spec.matches(
                app_source=app_source,
                operating_system=operating_system,
                schema_version=schema_version,
                app_version=app_version,
            )
        )
        matching_ids = tuple(spec.adapter_id for spec in matches)
        if len(matches) > 1:
            return AdapterDecision(
                supported=False,
                adapter_id=None,
                reason="Plusieurs adaptateurs correspondent; l'écriture est refusée.",
                operation_supported=False,
                matching_adapters=matching_ids,
            )
        if not matches:
            return AdapterDecision(
                supported=False,
                adapter_id=None,
                reason=(
                    "Aucun adaptateur enregistré pour "
                    f"source={app_source!r}, OS={operating_system!r}, "
                    f"schéma={schema_version!r}, version={format_version(app_version)}."
                ),
                operation_supported=False,
            )
        spec = matches[0]
        operation_supported = spec.supports(operation)
        if not operation_supported:
            return AdapterDecision(
                supported=False,
                adapter_id=spec.adapter_id,
                reason=f"L'adaptateur ne déclare pas l'opération {operation!r}.",
                operation_supported=False,
                matching_adapters=matching_ids,
                spec=spec,
            )
        return AdapterDecision(
            supported=True,
            adapter_id=spec.adapter_id,
            reason="Compatibilité confirmée par le registre.",
            operation_supported=True,
            matching_adapters=matching_ids,
            spec=spec,
        )


def format_version(version: VersionTuple | None) -> str:
    return ".".join(str(value) for value in version) if version else "inconnue"


def default_registry() -> AdapterRegistry:
    """Return the safe, intentionally small registry shipped with the project."""

    return AdapterRegistry(
        [
            AdapterSpec(
                adapter_id="capcut-windows-9.2.x",
                app_source="cc",
                operating_system="windows",
                schema_versions=frozenset({360000}),
                min_app_version=(9, 2),
                max_app_version=(9, 2),
                operations=frozenset({"inspect", "split", "remove-ripple", "separate"}),
                description="CapCut Desktop Windows international, schéma 360000, série 9.2.x.",
            ),
            AdapterSpec(
                adapter_id="capcut-windows-9.5-cut-repair",
                app_source="cc",
                operating_system="windows",
                schema_versions=frozenset({360000}),
                min_app_version=(9, 5),
                max_app_version=(9, 5),
                operations=frozenset({"inspect", "cut-repair"}),
                description=(
                    "CapCut Desktop Windows international 9.5.x, schéma 360000; "
                    "inspection et réparations de coupe par manifeste uniquement."
                ),
            ),
        ]
    )


def describe_registry(registry: AdapterRegistry | None = None) -> list[dict[str, Any]]:
    registry = registry or default_registry()
    return [spec.to_dict() for spec in registry.specs()]
