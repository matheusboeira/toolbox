import { StatusPedido, of } from './status';

type Control = { value: string };
type Form = { get(name: string): Control };

export class PedidoComponent {
  status = StatusPedido.Aberto;
  ultimo = '';

  constructor(private form: Form) {}

  salvar(): void {
    const nome = this.form.get('nome').value;
    if (nome.length > 0) {
      this.status = StatusPedido.Aprovado;
    }
    of(nome).subscribe((value) => {
      this.ultimo = value;
    });
  }
}
