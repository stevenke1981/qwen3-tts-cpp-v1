SHELL := /bin/sh

.PHONY: help setup-models build-cpu up-cpu build-cuda up-cuda down logs smoke validate

help:
	@echo "make setup-models  Download and convert Qwen3-TTS models"
	@echo "make build-cpu     Build the CPU image"
	@echo "make up-cpu        Start the CPU service"
	@echo "make build-cuda    Build the CUDA image"
	@echo "make up-cuda       Start the CUDA service"
	@echo "make smoke         Run API smoke tests"
	@echo "make validate      Run package static validation"

setup-models:
	./scripts/setup-models.sh

build-cpu:
	docker compose -f compose.cpu.yml build

up-cpu:
	docker compose -f compose.cpu.yml up -d --build

build-cuda:
	docker compose -f compose.cuda.yml build

up-cuda:
	docker compose -f compose.cuda.yml up -d --build

down:
	-docker compose -f compose.cpu.yml down
	-docker compose -f compose.cuda.yml down

logs:
	docker compose -f compose.cpu.yml logs -f

smoke:
	./scripts/smoke-test.sh

validate:
	./scripts/validate-package.sh
