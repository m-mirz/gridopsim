<script lang="ts">
  let dialog: HTMLDialogElement;
  export const open = () => dialog.showModal();
</script>

<dialog bind:this={dialog} aria-labelledby="about-title">
  <h2 id="about-title">What is calculated, and what is not</h2>
  <p>
    Every 15 minutes, every 15 seconds while a line is overloaded, and after every action, the island is solved as an AC power flow by
    <a href="https://github.com/m-mirz/gridoxide">gridoxide</a>: voltages, active and reactive flows, currents and losses.
    Each substation is a double busbar with a coupler, breakers and disconnectors.
  </p>
  <p>
    Demand follows a curve over the day, mixed from a midwinter and a midsummer day by the time of year, and each consumer grows
    by a fixed rate every year. All days are working days, and demand does not depend on temperature or voltage. The gas forecast
    follows the same curves, for the consumers supplied now.
  </p>
  <p>
    Each line has overload protection with a thermal image of its conductor: the temperature rise follows the square of the current
    with a time constant of 15 minutes, and the line trips at the permissible rise. The rating is the same in any weather. A tripped line
    stays open until you close it.
  </p>
  <p>
    A 110 kV line costs 0.4 million euros per kilometre and a million for the bay at each end, and the grid fee is 40 euros per MWh.
    A day played earns what the 15 days it stands for would. Building is far quicker than in reality, where permits alone take years.
    What you give up while it is being built returns the money for the rest, and what is built returns none.
  </p>
  <p>Not in the game yet:</p>
  <ul>
    <li>Overload protection of the lines is the only one: there are no faults, and nothing trips at low voltage but load.</li>
    <li>Consumers are connected at 110 kV, with no 110/20 kV transformer. Their feeders only divide the load for shedding.</li>
    <li>New consumers wait for a connection as long as it takes, and refusing them costs nothing.</li>
    <li>The only income is the grid fee, and building the only cost: no upkeep, no interest, and nobody charges you for losses.</li>
    <li>The gas plant has no minimum output, no reactive limits and no start-up time.</li>
  </ul>
  <p>
    Left out on purpose: frequency and everything faster than steady state. Load is shed where the plants cannot cover it, where
    a consumer's voltage would be below 0.80 pu, and where the power flow has no solution. Below 0.90 pu there is a warning.
    Whole feeders are opened, least important consumer first, and closed again as soon as the grid can carry them. A month is played as two days.
  </p>
  <p><a href="{import.meta.env.BASE_URL}third-party-licenses.txt">Licences of the software in this page</a></p>
  <form method="dialog"><button class="button">Close</button></form>
</dialog>

<style>
  dialog {
    max-width: 560px;
    padding: 22px 26px;
    border: 0;
    border-radius: 8px;
    color: var(--ink);
  }

  dialog::backdrop {
    background: rgb(23 48 58 / 0.4);
  }

  dialog > * + * {
    margin-top: 10px;
  }

  ul {
    padding-left: 20px;
    margin-bottom: 0;
  }

  a {
    color: inherit;
  }
</style>
