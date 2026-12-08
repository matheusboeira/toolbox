(function() {
	// src/utils.ts
	function formatDate(date) {
		return date.toISOString().slice(0, 10);
	}
	// src/cart.ts
	var Cart = class {
		items = [];
		total() {
			let sum = 0;
			for (const item of this.items) sum += item.price * item.quantity;
			return sum;
		}
		label(id) {
			return "id-" + id + " " + formatDate(/* @__PURE__ */ new Date(0));
		}
	};
	function discount(value, percent) {
		return value - value * percent / 100;
	}
	// src/status.ts
	function of(value) {
		return { subscribe: (next) => next(value) };
	}
	// src/pedido.component.ts
	var PedidoComponent = class {
		form;
		status = "aberto";
		ultimo = "";
		constructor(form) {
			this.form = form;
		}
		salvar() {
			const nome = this.form.get("nome").value;
			if (nome.length > 0) this.status = "aprovado";
			of(nome).subscribe((value) => {
				this.ultimo = value;
			});
		}
	};
	// src/main.ts
	window.fixtures = {
		Cart,
		discount,
		PedidoComponent
	};
})();

//# sourceMappingURL=dev.js.map