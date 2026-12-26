{
  "schema_version": 1,
  "waybill_sha": "1c7c43237b6d42e65190b2ee7bce34edddab7224",
  "corpus_sha": "1c7c43237b6d42e65190b2ee7bce34edddab7224",
  "sbomqs_version": "v2.1.1",
  "started_at": "2026-12-26T02:40:57Z",
  "finished_at": "2026-12-26T02:41:26Z",
  "runner": "Darwin Michaels-MacBook-Pro.local 27.2.0 Darwin Kernel Version 27.2.0: Wed Oct 14 23:47:58 PDT 2026; root:xnu-13432.41.4~25/RELEASE_ARM64_T6050 arm64",
  "measurements": [
    {
      "name": "cpp-mongo",
      "status": "measured",
      "wall_ms": 15390,
      "sbomqs": {
        "cyclonedx": 6.106161701985872
      },
      "pkgs": 425,
      "files": 306,
      "edges": 559,
      "nodes_with_out_edges": 165,
      "max_depth": 7,
      "flat": false,
      "graph_completeness": "partial",
      "sbom_bytes": 1271802
    },
    {
      "name": "pants-backend-ai",
      "status": "measured",
      "wall_ms": 3155,
      "sbomqs": {
        "cyclonedx": 7.206552547176848
      },
      "pkgs": 267,
      "files": 59,
      "edges": 660,
      "nodes_with_out_edges": 145,
      "max_depth": 5,
      "flat": false,
      "graph_completeness": "partial",
      "sbom_bytes": 784787
    },
    {
      "name": "python-ansible",
      "status": "measured",
      "wall_ms": 3227,
      "sbomqs": {
        "cyclonedx": 5.808612804878049
      },
      "pkgs": 80,
      "files": 359,
      "edges": 80,
      "nodes_with_out_edges": 2,
      "max_depth": 2,
      "flat": false,
      "graph_completeness": "partial",
      "sbom_bytes": 781639
    },
    {
      "name": "python-pytorch",
      "status": "measured",
      "wall_ms": 6872,
      "sbomqs": {
        "cyclonedx": 6.1272201303156955
      },
      "pkgs": 327,
      "files": 63,
      "edges": 328,
      "nodes_with_out_edges": 25,
      "max_depth": 2,
      "flat": false,
      "graph_completeness": "partial",
      "sbom_bytes": 748783
    },
    {
      "name": "uv-meilisearch-python",
      "status": "measured",
      "wall_ms": 176,
      "sbomqs": {
        "cyclonedx": 6.75
      },
      "pkgs": 30,
      "files": 1,
      "edges": 30,
      "nodes_with_out_edges": 2,
      "max_depth": 2,
      "flat": false,
      "graph_completeness": "partial",
      "sbom_bytes": 53777
    }
  ],
  "violations": [
    {
      "target": "uv-meilisearch-python",
      "metric": "flat",
      "expected": true,
      "observed": false
    }
  ],
  "config_errors": []
}